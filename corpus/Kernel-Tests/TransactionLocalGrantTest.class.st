"The grants of plans admitted inside a transaction (spec §4.11.5–4.11.6, §4.16.1, §4.16.4–4.16.6,
§4.21.10, §4.23.8, §16.6, §20.13; ADR-020 H.2, H.5, H.7, I.5, I.6; slice WS-A10.2) beside the
rows of Conformance-TransactionLocal: a member's explicit return of its transaction-local lease
is a deferred return — begun at once, its own access to the footprint refused from then on while
the exclusion stands for everyone else, and completed at its establishment (H.7; D35, question
9) —, which a re-execution undoes, its leases given back (E.1), and a discarded atomicNested:
layer drops; an ordinary lease's return stays refused inside a transaction (ADR-019 H.3); an
abandoned operation's grants return after #familyDoomed and its members' discards and before the
owner's retry (I.6, E.3); temporary footprints over an ordinary lease, held from outside the
transaction, are refused before effect (D35, question 8), and specifications that another
execution's transaction has lent are waited for (§4.16.6); and a sequential lending inside a
transaction grants position i + 1 only once position i is established and its grant returned
(§4.16.5's sixth rule), its regrant waiting out an ordinary waiter's pending count and dooming a
younger holder at an older transaction's registration (I.5; D35, question 5). Callbacks and tasks
are class-side methods, so that no block sent to a boundary operation captures the test case;
external executions are tasks named for their roles."
Class {
	#name : #TransactionLocalGrantTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #notes }
TransactionLocalGrantTest class >> note: aString [
	"Arrive at the checkpoint named aString: a note that survives every rollback, a member's
	discard and a doom included."
	Checkpoint reach: aString asSymbol
]

{ #category : #probing }
TransactionLocalGrantTest class >> faultOf: aBlock [
	"#ok after aBlock completed, or the class name of the authority, borrow or transaction error it
	signalled, as a Symbol."
	^ [ aBlock value. #ok ]
		on: OwnershipError, BorrowConflict, InvalidFootprint, TransactionEffectError
		do: [ :e | e return: e class name asSymbol ]
]

{ #category : #waiting }
TransactionLocalGrantTest class >> isProcessNamed: aString waitingOn: aKind [
	"Whether a live process named aString is parked on a wait of aKind (RuntimeDiagnostics
	processes rows { pid. name. band. state. waitKind. ... })."
	^ RuntimeDiagnostics processes anySatisfy: [ :row |
		(row at: 2) = aString and: [ (row at: 4) == #waiting and: [ (row at: 5) == aKind ] ] ]
]

{ #category : #waiting }
TransactionLocalGrantTest class >> awaitAccessWaitOf: aString [
	"Yield until a process named aString is parked on a waiting access (#access). Runs inside an
	attempt: diagnostics and yields are never rolled back."
	[ self isProcessNamed: aString waitingOn: #access ] whileFalse: [ Processor yield ]
]

{ #category : #waiting }
TransactionLocalGrantTest class >> awaitNote: aSymbol [
	"Yield until the checkpoint aSymbol has been passed."
	[ RuntimeDiagnostics checkpointTrace includes: aSymbol ] whileFalse: [ Processor yield ]
]

{ #category : #tasks }
TransactionLocalGrantTest class >> write: aValue into: aReference named: aString log: aLog [
	"An ordinary writer named aString: arrive at #<aString>Begins, write aValue into cell 1 of
	aReference with at:put: — which a transaction-local grant suspends transparently —, note
	#<aString>Wrote and log the fault it met (#ok for none) into cell 1 of aLog."
	| fault |
	Processor activeProcess name: aString.
	Checkpoint reach: (aString , 'Begins') asSymbol.
	fault := self faultOf: [ aReference at: 1 put: aValue ].
	self note: aString , 'Wrote'.
	aLog at: 1 put: fault.
	^ fault
]

{ #category : #callbacks }
TransactionLocalGrantTest class >> returningMember: aReference authority: anAuthority [
	"A member holding an exclusive transaction-local grant of aReference's storage: it waits for
	the writer's park, returns its lease explicitly — a deferred return, H.7 —, notes #returnedDR,
	and answers what its own access to the storage meets then and whether the writer still waits:
	whether one of many looks finds it parked, since a parked process may be awake for nothing
	during one (ADR-011 B.2)."
	| fault var tries |
	Processor activeProcess name: 'memberDR'.
	self note: #memberHoldsDR.
	self awaitAccessWaitOf: 'writerDR'.
	anAuthority leases first return.
	self note: #returnedDR.
	fault := self faultOf: [ aReference at: 1 ].
	1 to: 10 do: [ :k | Processor yield ].
	tries := 0.
	[ (self isProcessNamed: 'writerDR' waitingOn: #access) or: [ tries >= 10000 ] ] whileFalse: [
		tries := tries + 1.
		Processor yield ].
	^ { fault. tries < 10000 }
]

{ #category : #callbacks }
TransactionLocalGrantTest class >> reexecutedReturn: aReference cell: aCell authority: anAuthority [
	"A member holding an exclusive transaction-local grant of aReference's storage: it notes what
	its access to the storage meets; in its first execution it then returns its lease deferred,
	notes what its access meets afterwards, reads aCell and arrives at #memberReadRX, where the
	script holds it while the test writes aCell, so that its establishment finds the read stale
	and re-executes it (ADR-020 E.1). Answers what its first access met."
	| first fault |
	Processor activeProcess name: 'memberRX'.
	first := (RuntimeDiagnostics checkpointTrace includes: #returnedRX) not.
	fault := self faultOf: [ aReference at: 1 ].
	self note: 'accessRX ' , fault.
	first ifTrue: [
		anAuthority leases first return.
		self note: #returnedRX.
		self note: 'afterReturnRX ' , (self faultOf: [ aReference at: 1 ]).
		aCell at: 1.
		Checkpoint reach: #memberReadRX ].
	^ fault
]

{ #category : #tasks }
TransactionLocalGrantTest class >> reexecutionReading: aCell log: aLog [
	"In a task named 'ownerRX', the manager of a fresh storage: one member holds it exclusively
	(reexecutedReturn:cell:authority:); the task logs the transaction's answer."
	| control storage plan answer |
	Processor activeProcess name: 'ownerRX'.
	control := SharedStorage managedSize: 1 initial: #before.
	storage := control readWrite.
	plan := BorrowRequest exclusiveEach: { control footprint }.
	answer := Transaction atomic: [
		(#(1)
			parallelCollect: [ :i :authority |
				TransactionLocalGrantTest reexecutedReturn: storage cell: aCell authority: authority ]
			under: plan) first ].
	aLog at: 1 put: answer.
	^ #done
]

{ #category : #callbacks }
TransactionLocalGrantTest class >> layerReturn: aReference authority: anAuthority [
	"A member holding an exclusive transaction-local grant of aReference's storage: inside an
	atomicNested: layer it returns its lease deferred, notes what its access meets there, and fails
	the layer; handled, it answers what its access meets after the layer's discard."
	[ Transaction atomicNested: [
		anAuthority leases first return.
		self note: 'insideLayer ' , (self faultOf: [ aReference at: 1 ]).
		Error signal: 'the layer is discarded' ] ]
		on: Error
		do: [ :e | e return: nil ].
	^ self faultOf: [ aReference at: 1 ]
]

{ #category : #tasks }
TransactionLocalGrantTest class >> readWaiting: aReference log: aLog [
	"An ordinary reader named 'readerAB': once the member wrote, it reads cell 1 of aReference —
	waiting transparently while the member's exclusive transaction-local grant lives — and logs the
	value it read."
	Processor activeProcess name: 'readerAB'.
	self awaitNote: #memberWroteAB.
	aLog at: 1 put: (aReference at: 1).
	self note: #readerReadAB.
	^ #read
]

{ #category : #tasks }
TransactionLocalGrantTest class >> olderWriting: aReference log: aLog [
	"The older transaction of the sequential regrant's doom, in a task named 'olderSD': its first
	attempt is held at #olderHeldSD until the holder's first member holds the lent footprint; then
	it writes cell 1 of aReference, meets the younger transaction's transaction-local grant, retries
	and waits for its return registered with its age (ADR-020 I.4, I.5); its next attempt writes and
	commits. It logs #committed and notes #olderCommittedSD."
	| outcome |
	Processor activeProcess name: 'olderSD'.
	outcome := Transaction atomic: [
		Checkpoint reach: #olderHeldSD.
		aReference at: 1 put: #older.
		#committed ].
	self note: #olderCommittedSD.
	aLog at: 1 put: outcome.
	^ outcome
]

{ #category : #callbacks }
TransactionLocalGrantTest class >> holdSpecificationsUntilAsked: aString [
	"A member holding the specifications of the round aString: it lets the reader go and keeps the
	grant until the reader is parked on its access, or has its answer without waiting."
	self note: 'held' , aString.
	[ (self isProcessNamed: 'reader' , aString waitingOn: #access) or: [
		RuntimeDiagnostics checkpointTrace includes: ('answered' , aString) asSymbol ] ]
		whileFalse: [ Processor yield ]
]

{ #category : #tasks }
TransactionLocalGrantTest class >> describeRangesBy: specifications lease: aLease round: aString [
	"Once the specifications are lent, describe the range of a fresh Array they name: the range's
	length, or the class name of the fault met."
	| array answer |
	Processor activeProcess name: 'reader' , aString.
	array := aLease allocateDuring: [ Array new: 4 ].
	self awaitNote: ('held' , aString) asSymbol.
	answer := [ (aLease temporaryDisjointRangesOf: array specifications: specifications) first length ]
		on: OwnershipError, InvalidFootprint
		do: [ :e | e return: e class name asSymbol ].
	self note: 'answered' , aString.
	^ answer
]

{ #category : #notes }
TransactionLocalGrantTest >> trace [
	"The checkpoint names passed since the test began or its script was installed, in pass order."
	^ RuntimeDiagnostics checkpointTrace
]

{ #category : #notes }
TransactionLocalGrantTest >> arrivalsAt: aSymbol [
	"How many times the checkpoint aSymbol was passed, by any process."
	^ self trace count: [ :each | each == aSymbol ]
]

{ #category : #notes }
TransactionLocalGrantTest >> notesBeginningWith: aString [
	"The passed checkpoint names that begin with aString, in pass order, as an Array."
	^ (self trace select: [ :each | each beginsWith: aString ]) asArray
]

{ #category : #notes }
TransactionLocalGrantTest >> indexOf: aSymbol occurrence: anInteger [
	"The position in the trace of the anInteger-th pass of aSymbol, or 0."
	| var seen |
	seen := 0.
	self trace doWithIndex: [ :each :index |
		each == aSymbol ifTrue: [
			seen := seen + 1.
			seen = anInteger ifTrue: [ ^ index ] ] ].
	^ 0
]

{ #category : #notes }
TransactionLocalGrantTest >> lastIndexOf: aSymbol before: anIndex [
	"The position in the trace of the last pass of aSymbol before position anIndex, or 0."
	| var last |
	last := 0.
	self trace doWithIndex: [ :each :index |
		(index < anIndex and: [ each == aSymbol ]) ifTrue: [ last := index ] ].
	^ last
]

{ #category : #'tests - deferred returns' }
TransactionLocalGrantTest >> testADeferredReturnCompletesAtTheEstablishment [
	"ADR-020 H.7, I.6 (D35, question 9; §4.11.5, §4.16.1): a member returns its exclusive
	transaction-local lease explicitly while an ordinary writer waits for it. The return begins at
	once — the lease leaves the member's context, so its own access to the storage meets
	OwnershipError (I.1) — and completes only at the member's establishment: until then the
	exclusion stands, the writer still waiting; the owner returns the grant (#leaseReturned) at the
	establishment, and only then does the write land."
	| control storage plan log script var answer |
	control := SharedStorage managedSize: 1 initial: #before.
	storage := control readWrite.
	plan := BorrowRequest exclusiveEach: { control footprint }.
	log := SharedStorage size: 1 initial: nil.
	script := ScheduleScript named: #deferredReturnCompletesDR.
	script checkpoint: #memberHoldsDR for: 'memberDR' occurrence: 1.
	script checkpoint: #writerDRBegins for: 'writerDR'.
	script order: #memberHoldsDR before: #writerDRBegins.
	self runSchedule: script during: [
		| writer |
		writer := Task execute: [ TransactionLocalGrantTest write: #after into: storage named: 'writerDR' log: log ].
		answer := Transaction atomic: [
			(#(1)
				parallelCollect: [ :i :authority | TransactionLocalGrantTest returningMember: storage authority: authority ]
				under: plan) first ].
		self assert: #ok equals: writer observation value ].
	self assert: #(#OwnershipError true) equals: answer.
	self assert: #after equals: (storage at: 1).
	self assert: #ok equals: (log at: 1).
	self assert: (self indexOf: #returnedDR occurrence: 1) < (self indexOf: #childEstablished occurrence: 1).
	self assert: (self indexOf: #returnedDR occurrence: 1) < (self indexOf: #leaseReturned occurrence: 1).
	self assert: (self indexOf: #leaseReturned occurrence: 1) < (self indexOf: #writerDRWrote occurrence: 1)
]

{ #category : #'tests - deferred returns' }
TransactionLocalGrantTest >> testAReexecutionUndoesADeferredReturn [
	"ADR-020 E.1, H.7: a member returns its lease deferred — its access refused from then on — and
	is then re-executed, its read gone stale: the deferred return was tentative state of the
	discarded execution, dropped with it — its handle restored by the undo replay — and the
	re-execution runs under the plan accepted at admission, its lease in its context again, so its
	access is admitted."
	| cell log script |
	cell := SharedStorage size: 1 initial: 0.
	log := SharedStorage size: 1 initial: nil.
	script := ScheduleScript named: #reexecutionUndoesReturnRX.
	script checkpoint: #memberReadRX for: 'memberRX' occurrence: 1.
	script checkpoint: #cellWrittenRX.
	script order: #cellWrittenRX before: #memberReadRX.
	self runSchedule: script during: [
		| task |
		task := Task execute: [ TransactionLocalGrantTest reexecutionReading: cell log: log ].
		Checkpoint await: #memberReadRX.
		cell at: 1 put: 1.
		Checkpoint reach: #cellWrittenRX.
		self assert: #done equals: task observation value ].
	self assert: #ok equals: (log at: 1).
	self assert: 1 equals: (self arrivalsAt: #childInvalidated).
	self
		assert: #(#'accessRX ok' #'afterReturnRX OwnershipError' #'accessRX ok')
		equals: (self trace select: [ :each | (each beginsWith: 'accessRX') or: [ each beginsWith: 'afterReturnRX' ] ]) asArray
]

{ #category : #'tests - deferred returns' }
TransactionLocalGrantTest >> testADiscardedLayerDropsItsDeferredReturn [
	"ADR-020 H.7, B.2: inside an atomicNested: layer a member returns its lease deferred — its
	access inside the layer refused —, and the layer fails: its discard drops the return, the
	lease back in the member's context, so the member's access after the layer is admitted; the
	grant returns at the establishment, after which the owner writes the storage again."
	| control storage plan answer |
	control := SharedStorage managedSize: 1 initial: #before.
	storage := control readWrite.
	plan := BorrowRequest exclusiveEach: { control footprint }.
	answer := Transaction atomic: [
		(#(1)
			parallelCollect: [ :i :authority | TransactionLocalGrantTest layerReturn: storage authority: authority ]
			under: plan) first ].
	self assert: #ok equals: answer.
	self assert: #(#'insideLayer OwnershipError') equals: (self notesBeginningWith: 'insideLayer ').
	storage at: 1 put: #owner.
	self assert: #owner equals: (storage at: 1)
]

{ #category : #'tests - deferred returns' }
TransactionLocalGrantTest >> testAnOrdinaryLeaseIsNotReturnedInsideATransaction [
	"ADR-019 H.3, ADR-020 H.7: a fork holding an ordinary lease runs a transaction that returns
	the lease explicitly: TransactionEffectError before effect — a holder's in-place writes rely on
	its ordinary grant outliving the attempt —; the lease returns at the fork's settlement."
	| region data footprint log |
	region := OwnedRegion create.
	data := region allocateDuring: [ Array new: 1 ].
	footprint := region registerRangeOf: data from: 1 length: 1.
	log := SharedStorage size: 1 initial: nil.
	TaskScope run: [ :scope |
		scope
			fork: [ :authority |
				log at: 1 put: (Transaction atomic: [
					TransactionLocalGrantTest faultOf: [ authority leases first return ] ]) ]
			under: (BorrowRequest exclusive: footprint).
		scope join ].
	self assert: #TransactionEffectError equals: (log at: 1).
	data at: 1 put: #owner.
	self assert: #owner equals: (data at: 1)
]

{ #category : #'tests - returns' }
TransactionLocalGrantTest >> testAnAbandonmentReturnsTheGrantsBeforeTheRetry [
	"ADR-020 E.3, I.6 (§4.16.5: 'parent retry first stops affected children and returns their
	grants'; 'rollback restores authority only after discarded executions can no longer use it'):
	a member holding an exclusive transaction-local grant writes the storage tentatively and is
	held while a driver writes the trigger the parent read; released, it reads the trigger and the
	transaction is doomed. #familyDoomed, then the member's discard — the reader waiting for the
	grant reads the value from before the member's write —, then the return of its grant
	(#leaseReturned) before the owner's retry (#atomicRetrying); the retried member writes again and
	the commit publishes it."
	| control storage plan trigger log script var answers |
	Processor activeProcess name: 'ownerAB'.
	control := SharedStorage managedSize: 1 initial: #before.
	storage := control readWrite.
	plan := BorrowRequest exclusiveEach: { control footprint }.
	trigger := SharedStorage size: 1 initial: 0.
	log := SharedStorage size: 1 initial: nil.
	script := ScheduleScript named: #abandonmentReturnsBeforeRetryAB.
	script checkpoint: #memberHeldAB for: 'memberAB' occurrence: 1.
	script checkpoint: #triggerWrittenAB.
	script order: #triggerWrittenAB before: #memberHeldAB.
	self runSchedule: script during: [
		| reader |
		reader := Task execute: [ TransactionLocalGrantTest readWaiting: storage log: log ].
		Task execute: [
			Checkpoint await: #memberHeldAB.
			trigger at: 1 put: 1.
			Checkpoint reach: #triggerWrittenAB ].
		answers := Transaction atomic: [
			trigger at: 1.
			#(1) parallelCollect: [ :i |
					Processor activeProcess name: 'memberAB'.
					storage at: 1 put: #member.
					TransactionLocalGrantTest note: #memberWroteAB.
					[ (TransactionLocalGrantTest isProcessNamed: 'readerAB' waitingOn: #access)
						or: [ RuntimeDiagnostics checkpointTrace includes: #readerReadAB ] ]
							whileFalse: [ Processor yield ].
					Checkpoint reach: #memberHeldAB.
					trigger at: 1 ]
				under: plan ].
		self assert: #read equals: reader observation value ].
	self assert: #(1) equals: answers asArray.
	self assert: #before equals: (log at: 1).
	self assert: #member equals: (storage at: 1).
	self assert: 1 equals: (self arrivalsAt: #familyDoomed).
	self assert: (self indexOf: #familyDoomed occurrence: 1) < (self indexOf: #leaseReturned occurrence: 1).
	self assert: (self indexOf: #leaseReturned occurrence: 1) < (self indexOf: #atomicRetrying occurrence: 1)
]

{ #category : #'tests - temporary footprints' }
TransactionLocalGrantTest >> testTemporaryFootprintsOverAnOrdinaryLeaseAreRefused [
	"ADR-020 H.5 (D35, question 8; §4.23.8: temporary footprints are 'available only as part of
	transaction-compatible collection authority setup'): a fork holding an ordinary allocation
	lease runs a transaction that allocates under it and asks for temporary footprints over its
	fresh object: TransactionEffectError before effect — no temporary footprint is established —,
	and the transaction commits."
	| region log before |
	region := OwnedRegion create.
	log := SharedStorage size: 2 initial: nil.
	before := RuntimeDiagnostics ledgerCounts at: 15.
	TaskScope run: [ :scope |
		scope
			fork: [ :authority |
				| lease |
				lease := authority allocationNamed: #growth.
				log at: 1 put: (Transaction atomic: [
					| buffer |
					buffer := lease allocateDuring: [ Array new: 2 ].
					TransactionLocalGrantTest faultOf: [
						lease temporaryDisjointRangesOf: buffer specifications: #(#(1 1)) ] ]).
				log at: 2 put: (RuntimeDiagnostics ledgerCounts at: 15) ]
			under: (AllocationRequest into: region named: #growth).
		scope join ].
	self assert: #TransactionEffectError equals: (log at: 1).
	self assert: before equals: (log at: 2)
]

{ #category : #'tests - temporary footprints' }
TransactionLocalGrantTest >> testSpecificationsLentByAnotherTransactionAreWaitedFor [
	"The specifications of temporary footprints, or one pair { first. count } of them, lie in a
	shared region, and another execution's transaction has lent them to its member. The holder of
	the allocation lease is otherwise authorized to read them: it waits for the grant's return and
	then describes the range; no OwnershipError or InvalidFootprint (§4.16.6)."
	| seen |
	seen := #('Specs' 'Pair') collect: [ :round | | shared pair specifications lent footprint region |
		shared := SharedRegion create.
		pair := shared allocateDuring: [ Array with: 1 with: 1 ].
		specifications := shared allocateDuring: [ Array with: pair ].
		lent := round = 'Pair' ifTrue: [ pair ] ifFalse: [ specifications ].
		footprint := shared registerSubregionContaining: { lent }.
		region := OwnedRegion create.
		TaskScope run: [ :scope | | reader |
			reader := scope
				fork: [ :authority |
					TransactionLocalGrantTest
						describeRangesBy: specifications
						lease: (authority allocationNamed: #growth)
						round: round ]
				under: (AllocationRequest into: region named: #growth).
			Transaction atomic: [
				#(1)
					parallelCollect: [ :i |
						TransactionLocalGrantTest holdSpecificationsUntilAsked: round ]
					under: (BorrowRequest exclusiveEach: { footprint }) ].
			reader value ] ].
	self assert: #(1 1) equals: seen
]

{ #category : #'tests - sequential lending' }
TransactionLocalGrantTest >> testASequentialLendingInsideATransaction [
	"ADR-020 H.5 (§4.16.4, §4.16.5's sixth rule): inside a transaction a shared storage lent
	sequentially is granted to each member in input order, position i + 1 only once position i is
	established and its grant returned: each member reads its predecessor's established write
	and arrives at #leaseGranted; the commit publishes the last, and no grant outlives the
	operation."
	| control shared plan |
	control := SharedStorage managedSize: 1 initial: 0.
	shared := control readWrite.
	plan := BorrowRequest sequential: control footprint.
	Transaction atomic: [
		#(1 2 3 4)
			parallelDo: [ :i | shared at: 1 put: (shared at: 1) * 10 + i ]
			under: plan ].
	self assert: 1234 equals: (shared at: 1).
	self assert: 4 equals: (self arrivalsAt: #leaseGranted).
	self assert: 4 equals: (self arrivalsAt: #childEstablished).
	self assert: 0 equals: (RuntimeDiagnostics leases count: [ :row | (row at: 2) == #transactionLocal ])
]

{ #category : #'tests - sequential lending' }
TransactionLocalGrantTest >> testASequentialRegrantWaitsOutAnOrdinaryWaiter [
	"ADR-020 I.5 (D35, question 5: 'a regrant waits out an ordinary waiter's count'): an ordinary
	writer waits for the first member's sequential grant; the grant's return wakes it, and a script
	holds it before its write (#awaitBeforeAccess) until the second member has started: the second
	member's regrant meets the writer's registration in the storage's pending count and waits —
	no doom —, and only once the write has landed and released the count does it receive the
	grant (#leaseGranted). The members' writes are blind, so the commit publishes the second's."
	| control shared plan log script performing |
	control := SharedStorage managedSize: 1 initial: 0.
	shared := control readWrite.
	plan := BorrowRequest sequential: control footprint.
	log := SharedStorage size: 1 initial: nil.
	script := ScheduleScript named: #sequentialRegrantWaitsSW.
	script checkpoint: #memberHoldsSW for: 'memberSW1' occurrence: 1.
	script checkpoint: #writerSWBegins for: 'writerSW'.
	script order: #memberHoldsSW before: #writerSWBegins.
	script checkpoint: #callbackStarted for: nil occurrence: 2.
	script checkpoint: #awaitBeforeAccess for: 'writerSW' occurrence: 1.
	script order: #callbackStarted before: #awaitBeforeAccess.
	self runSchedule: script during: [
		| writer |
		writer := Task execute: [ TransactionLocalGrantTest write: 100 into: shared named: 'writerSW' log: log ].
		Transaction atomic: [
			#(1 2)
				parallelDo: [ :i |
					Processor activeProcess name: 'memberSW' , i printString.
					i = 1 ifTrue: [
						TransactionLocalGrantTest note: #memberHoldsSW.
						TransactionLocalGrantTest awaitAccessWaitOf: 'writerSW' ].
					shared at: 1 put: i ]
				under: plan ].
		self assert: #ok equals: writer observation value ].
	self assert: 2 equals: (shared at: 1).
	self assert: #ok equals: (log at: 1).
	self assert: 0 equals: (self arrivalsAt: #familyDoomed).
	self assert: 2 equals: (self arrivalsAt: #leaseGranted).
	performing := self lastIndexOf: #awaitBeforeAccess before: (self indexOf: #writerSWWrote occurrence: 1).
	self assert: (performing > 0 and: [ performing < (self indexOf: #leaseGranted occurrence: 2) ])
]

{ #category : #'tests - sequential lending' }
TransactionLocalGrantTest >> testASequentialRegrantDoomsAYoungerHolder [
	"ADR-020 I.5 (D35, question 5: 'a younger holder's own sequential regrant meets the registration
	too and dooms that holder'): an older transaction meets the first member's sequential grant,
	retries and waits at its retry point for its return — the first member holds it until then, in
	the first round —,
	registered with its age in the storage's pending count; held
	at its next attempt's entry until the doom, it is still registered when the second member's
	regrant asks: the younger holder's transaction is doomed (#familyDoomed, its second member the
	detector), returns its grants and waits for the count; the older transaction commits, and the
	younger one retries and commits after it."
	| control shared plan log script |
	Processor activeProcess name: 'holderSD'.
	control := SharedStorage managedSize: 1 initial: 0.
	shared := control readWrite.
	plan := BorrowRequest sequential: control footprint.
	log := SharedStorage size: 1 initial: nil.
	script := ScheduleScript named: #sequentialRegrantDoomsSD.
	script checkpoint: #olderHeldSD for: 'olderSD' occurrence: 1.
	script checkpoint: #memberHoldsSD for: 'memberSD1' occurrence: 1.
	script order: #memberHoldsSD before: #olderHeldSD.
	script checkpoint: #familyDoomed.
	script checkpoint: #atomicEntered for: 'olderSD' occurrence: 2.
	script order: #familyDoomed before: #atomicEntered.
	self runSchedule: script during: [
		| older |
		older := Task execute: [ TransactionLocalGrantTest olderWriting: shared log: log ].
		Checkpoint await: #olderHeldSD.
		Transaction atomic: [
			#(1 2)
				parallelDo: [ :i |
					Processor activeProcess name: 'memberSD' , i printString.
					TransactionLocalGrantTest note: 'memberRanSD ' , i printString.
					i = 1 ifTrue: [
						TransactionLocalGrantTest note: #memberHoldsSD.
						[ (TransactionLocalGrantTest isProcessNamed: 'olderSD' waitingOn: #access)
							or: [ RuntimeDiagnostics checkpointTrace includes: #olderCommittedSD ] ]
								whileFalse: [ Processor yield ] ].
					shared at: 1 put: i ]
				under: plan ].
		self assert: #committed equals: older observation value ].
	self assert: 2 equals: (shared at: 1).
	self assert: #committed equals: (log at: 1).
	self assert: 1 equals: (self arrivalsAt: #familyDoomed).
	self assert: (self indexOf: #familyDoomed occurrence: 1) < (self indexOf: #olderCommittedSD occurrence: 1).
	self
		assert: (self indexOf: #olderCommittedSD occurrence: 1)
		< (self indexOf: #'memberRanSD 1' occurrence: 2)
]
