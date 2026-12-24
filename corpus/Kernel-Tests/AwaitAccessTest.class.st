"Suspended and waiting shared-storage access (spec §4.11.4, §4.14.2, §4.15.6, §31; ADR-019 I.1,
I.2, I.4; WS-A9.1, WS-A9.2). An access whose authority a live ordinary grant suspends signals
AccessSuspended, the refinement of OwnershipError that every OwnershipError handler receives,
and an access without authority signals OwnershipError itself (F-34.3-215's assertions). The
waiting forms awaitAt: and awaitAt:put: are validated as at: and at:put: are and performed at once
when nothing suspends them; under a suspending borrow they queue in the order they began waiting
(RuntimeDiagnostics processes reports #access), and the borrow's return lets the first one
revalidate and perform, which passes the turn on (F-34.3-216's two orders); the borrower and its
own fork are refused at once (F-34.3-217); a waiter cancelled while it waits leaves the cell, the
borrow and the order of the others alone (F-34.3-218); an access waits for the grants that suspend
it and behind an earlier access only when none suspends that one either, so a holder that waits for
what it lent on never waits for a stranger; waitChains follows a waiting access to the
borrower and names the cycle a borrower waiting for the waiter closes (I.4). The rows' tests are
Conformance-SharedAccess's (WS-D5); these cover their assertions until they run. Inside
Transaction atomic: (I.3, WS-A9.2b; §4.14.2: 'a waiting access follows the transaction's
coordination and recovery rules'): at: and at:put: under a borrow signal AccessSuspended inside
the attempt; the waiting forms are performed in the attempt when nothing suspends them,
AccessSuspended at once under the at-once rule, and otherwise the attempt rolls back, waits at
its retry point (#atomicRetrying, wait kind #access, a waitChains edge to the borrower) outside
the storage's FIFO, whose waiters keep their order, and re-executes once the borrow returns — a
retried attempt that no longer awaits strands nothing, and a cancellation while it waits ends the
transaction at its entry state. Checkpoint arrivals, never rolled back, count what discarded
attempts did. The waiters are independent tasks named for the diagnostics; children and tasks
report through SharedStorage cells and the class-side faultOf:, never through the test case,
which is process-owned and crosses no boundary."
Class {
	#name : #AwaitAccessTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #probing }
AwaitAccessTest class >> faultOf: aBlock [
	"#ok after aBlock completed, or the class name of the OwnershipError it signalled as a Symbol —
	#AccessSuspended or #OwnershipError: one handler of OwnershipError receives both. Class-side,
	so that a child calls it without capturing the test case."
	^ [ aBlock value. #ok ] on: OwnershipError do: [ :e | e return: e class name asSymbol ]
]

{ #category : #waiting }
AwaitAccessTest >> waitUntil: aBlock [
	"Yield until aBlock answers true; other processes make progress meanwhile."
	1 to: 2000000 do: [ :i |
		aBlock value ifTrue: [ ^ self ].
		Processor yield ].
	self fail: 'the awaited condition never held'
]

{ #category : #diagnostics }
AwaitAccessTest >> isProcessNamed: aString waitingOn: aKind [
	"Whether a live process named aString is parked on a wait of aKind (RuntimeDiagnostics
	processes rows { pid. name. band. state. waitKind. steps. pool })."
	^ RuntimeDiagnostics processes anySatisfy: [ :row |
		(row at: 2) = aString and: [ (row at: 4) == #waiting and: [ (row at: 5) == aKind ] ] ]
]

{ #category : #diagnostics }
AwaitAccessTest >> pidOf: aString [
	"The pid of the live process named aString, which waits until the test goes on. The look is
	repeated until it finds the process: a parked process may be woken for nothing (ADR-011 B.2),
	and until it has parked again its row carries no name."
	| var row |
	self waitUntil: [
		row := RuntimeDiagnostics processes detect: [ :each | (each at: 2) = aString ] ifNone: [ nil ].
		row notNil ].
	^ row at: 1
]

{ #category : #diagnostics }
AwaitAccessTest >> chainOf: aString [
	"The RuntimeDiagnostics waitChains chain { edges. cycle } holding an edge of the process named
	aString, or nil; edges are { pid. actor. waitKind. request. target. targetPid. known }."
	| pid |
	pid := self pidOf: aString.
	^ RuntimeDiagnostics waitChains
		detect: [ :chain | (chain at: 1) anySatisfy: [ :edge | (edge at: 1) = pid ] ]
		ifNone: [ nil ]
]

{ #category : #diagnostics }
AwaitAccessTest >> cycleOf: aString [
	"The chain of the process named aString, from the first look that shows it as a cycle: a
	process of the cycle woken for nothing (ADR-011 B.2) has no edge until it has parked again."
	| var chain |
	self waitUntil: [
		chain := self chainOf: aString.
		chain notNil and: [ chain at: 2 ] ].
	^ chain
]

{ #category : #diagnostics }
AwaitAccessTest >> edgeOf: aString [
	"The wait-chain edge of the process named aString, from the first look that shows one."
	| pid var chain |
	pid := self pidOf: aString.
	self waitUntil: [ (chain := self chainOf: aString) notNil ].
	^ (chain at: 1) detect: [ :edge | (edge at: 1) = pid ]
]

{ #category : #fixtures }
AwaitAccessTest >> holdBorrowOf: aControl in: aScope until: aFlag [
	"Fork a child of aScope that holds a read-only borrow of aControl's storage until cell 1 of
	aFlag holds true, and answer its ScopedResult once it holds (cell 2 of aFlag says so)."
	^ self hold: (BorrowRequest readOnly: aControl footprint) in: aScope until: aFlag
]

{ #category : #fixtures }
AwaitAccessTest >> hold: aBorrowRequest in: aScope until: aFlag [
	"Fork a child of aScope, named awaitHolder, that holds aBorrowRequest until cell 1 of aFlag
	holds true, and answer its ScopedResult once it holds (cell 2 of aFlag says so)."
	| holder |
	holder := aScope
		fork: [
			Processor activeProcess name: 'awaitHolder'.
			aFlag at: 2 put: true.
			[ aFlag at: 1 ] whileFalse: [ Processor yield ].
			#held ]
		under: aBorrowRequest.
	self waitUntil: [ aFlag at: 2 ].
	^ holder
]

{ #category : #diagnostics }
AwaitAccessTest >> arrivalsAt: aSymbol [
	"How many times the checkpoint aSymbol was passed since the test began, by any process: an
	arrival is recorded and never rolled back (ADR-019 B.8, P), so it counts what discarded
	attempts did too."
	^ RuntimeDiagnostics checkpointTrace count: [ :each | each == aSymbol ]
]

{ #category : #tests }
AwaitAccessTest >> testSuspendedAuthorityIsAccessSuspendedAndMissingAuthorityOwnershipError [
	"F-34.3-215 (§4.11.4, §4.15.4–4.15.6; ADR-019 I.1): while a child holds an exclusive borrow of
	a subregion and a read-only borrow of a shared storage, the owner's alias into the subregion
	and a write through the manager's read-write SharedReference signal AccessSuspended — the
	authority is present and the grants suspend it — and an on: OwnershipError do: handler
	receives it; reads of the storage proceed. A sibling that reaches the subregion's object
	through a footprint it borrowed has no authority there, and a write through a read-only
	SharedReference never had any: both are OwnershipError, not AccessSuspended. After the join
	the owner reaches both again."
	| region data holder part held control writer log flag |
	self assert: (AccessSuspended inheritsFrom: OwnershipError).
	region := OwnedRegion create.
	data := region allocateDuring: [ Array with: 1 with: 2 ].
	holder := region allocateDuring: [ Array with: data ].
	part := region registerSubregionContaining: (Array with: data).
	held := region registerSubregionContaining: (Array with: holder).
	control := SharedStorage managedSize: 1 initial: 0.
	writer := control readWrite.
	log := SharedStorage size: 2 initial: nil.
	flag := SharedStorage size: 1 initial: 0.
	TaskScope run: [ :scope |
		scope
			fork: [
				log at: 1 put: #holding.
				[ (flag at: 1) = 1 ] whileFalse: [ Processor yield ].
				#held ]
			under: (CapturePlan
				snapshotting: nil
				borrowing: { BorrowRequest exclusive: part. BorrowRequest readOnly: control footprint }
				allocating: nil).
		self waitUntil: [ (log at: 1) = #holding ].
		self assert: #AccessSuspended equals: (AwaitAccessTest faultOf: [ data at: 1 ]).
		self
			assert: AccessSuspended
			equals: ([ data at: 2 put: #owner. nil ] on: OwnershipError do: [ :e | e return: e class ]).
		self assert: #AccessSuspended equals: (AwaitAccessTest faultOf: [ writer at: 1 put: 5 ]).
		self assert: 0 equals: (writer at: 1).
		self assert: #OwnershipError equals: (AwaitAccessTest faultOf: [ writer readOnly at: 1 put: 6 ]).
		scope
			fork: [ log at: 2 put: (AwaitAccessTest faultOf: [ (holder at: 1) at: 1 ]) ]
			under: (BorrowRequest readOnly: held).
		self waitUntil: [ (log at: 2) notNil ].
		self assert: #OwnershipError equals: (log at: 2).
		flag at: 1 put: 1.
		scope join ].
	self assert: 1 equals: (data at: 1).
	data at: 2 put: #owner.
	self assert: #owner equals: (data at: 2).
	writer at: 1 put: 7.
	self assert: 7 equals: (writer at: 1)
]

{ #category : #tests }
AwaitAccessTest >> testTheWaitingFormsAreCheckedAndPerformedAtOnceWithoutABorrow [
	"§4.14.2; ADR-019 I.2's first two bullets: the waiting forms are validated as at: and at:put:
	are — a read-only reference's write OwnershipError, then the bounds (SubscriptOutOfBounds),
	then the value's admissibility (BoundaryViolation) — and, with no grant to suspend them,
	performed at once as at: and at:put: perform them; a read-only reference reads."
	| control ref |
	control := SharedStorage managedSize: 2 initial: 0.
	ref := control readWrite.
	self assert: 5 equals: (ref awaitAt: 1 put: 5).
	self assert: 5 equals: (ref awaitAt: 1).
	self assert: 5 equals: (ref readOnly awaitAt: 1).
	self assert: #OwnershipError equals: (AwaitAccessTest faultOf: [ ref readOnly awaitAt: 1 put: 6 ]).
	self should: [ ref awaitAt: 3 ] raise: SubscriptOutOfBounds.
	self should: [ ref awaitAt: 0 put: 6 ] raise: SubscriptOutOfBounds.
	self should: [ ref awaitAt: 2 put: OrderedCollection new ] raise: BoundaryViolation.
	self assert: 5 equals: (ref at: 1).
	self assert: 0 equals: (ref at: 2)
]

{ #category : #tests }
AwaitAccessTest >> testWaitingWritersProceedInTheOrderTheyBeganWaiting [
	"F-34.3-216's order waitingWritersInOrder (§4.14.2; ADR-019 I.2, I.4): two writers W1 and W2
	wait, in that order, while a child holds a read-only borrow of the storage — RuntimeDiagnostics
	processes reports both waiting on #access, the cell unchanged, and a read, which no read-only
	borrow suspends, is performed at once though writers wait —; at the borrow's return W1 writes,
	then W2, whose value stays."
	| control ref flag |
	control := SharedStorage managedSize: 1 initial: 0.
	ref := control readWrite.
	flag := SharedStorage size: 2 initial: false.
	TaskScope run: [ :scope |
		| first second |
		self holdBorrowOf: control in: scope until: flag.
		first := Task execute: [ Processor activeProcess name: 'awaitW1'. ref awaitAt: 1 put: #w1 ].
		self waitUntil: [ self isProcessNamed: 'awaitW1' waitingOn: #access ].
		second := Task execute: [ Processor activeProcess name: 'awaitW2'. ref awaitAt: 1 put: #w2 ].
		self waitUntil: [ self isProcessNamed: 'awaitW2' waitingOn: #access ].
		self assert: 0 equals: (ref at: 1).
		self assert: 0 equals: (ref awaitAt: 1).
		flag at: 1 put: true.
		scope join.
		self assert: #w1 equals: first value.
		self assert: #w2 equals: second value ].
	self assert: #w2 equals: (ref at: 1)
]

{ #category : #tests }
AwaitAccessTest >> testAWokenWaiterRevalidatesAndWaitsForASecondBorrow [
	"F-34.3-216's order waiterRevalidates (§4.14.2: 'before its linearization point, the access
	revalidates ... the grants then live'; ADR-019 I.2, P): W waits under a read-only borrow, which
	returns and wakes it; a second read-only borrow is accepted before W performs — the script
	holds W's first arrival at #awaitBeforeAccess until the test has forked the second borrower —,
	so W revalidates, finds the second grant and waits again, the cell unchanged; at the second
	return it writes."
	| control ref flags script |
	control := SharedStorage managedSize: 1 initial: 0.
	ref := control readWrite.
	flags := SharedStorage size: 4 initial: false.
	script := ScheduleScript named: #waiterRevalidates.
	script checkpoint: #awaitBeforeAccess for: 'awaitW' occurrence: 1.
	script checkpoint: #secondBorrowAccepted.
	script order: #secondBorrowAccepted before: #awaitBeforeAccess.
	self runSchedule: script during: [
		TaskScope run: [ :scope |
			| first w |
			first := scope
				fork: [
					flags at: 2 put: true.
					[ flags at: 1 ] whileFalse: [ Processor yield ].
					#first ]
				under: (BorrowRequest readOnly: control footprint).
			self waitUntil: [ flags at: 2 ].
			w := Task execute: [ Processor activeProcess name: 'awaitW'. ref awaitAt: 1 put: #w ].
			self waitUntil: [ self isProcessNamed: 'awaitW' waitingOn: #access ].
			flags at: 1 put: true.
			self assert: #first equals: first value.
			scope
				fork: [
					flags at: 4 put: true.
					[ flags at: 3 ] whileFalse: [ Processor yield ].
					#second ]
				under: (BorrowRequest readOnly: control footprint).
			self waitUntil: [ flags at: 4 ].
			Checkpoint reach: #secondBorrowAccepted.
			self waitUntil: [ self isProcessNamed: 'awaitW' waitingOn: #access ].
			self assert: 0 equals: (ref at: 1).
			flags at: 3 put: true.
			scope join.
			self assert: #w equals: w value ] ].
	self assert: #w equals: (ref at: 1)
]

{ #category : #tests }
AwaitAccessTest >> testTheBorrowerAndItsOwnForkAreSuspendedAtOnce [
	"F-34.3-217 (§4.14.2: 'an access whose suspending grant is held by the waiting execution or by
	one of its structured ancestors signals AccessSuspended at once'; ADR-019 I.2): a child holding
	a read-only borrow of the storage, and then a fork of its own scope, try awaitAt:put: — each
	gets AccessSuspended at once, nothing waits and the cell is unchanged —, while the borrower's
	awaitAt: reads at once, a read-only borrow suspending no read."
	| control ref log |
	control := SharedStorage managedSize: 1 initial: 0.
	ref := control readWrite.
	log := SharedStorage size: 3 initial: nil.
	TaskScope run: [ :scope |
		scope
			fork: [
				log at: 1 put: (AwaitAccessTest faultOf: [ ref awaitAt: 1 put: #borrower ]).
				log at: 2 put: (ref awaitAt: 1).
				TaskScope run: [ :inner |
					inner fork: [ log at: 3 put: (AwaitAccessTest faultOf: [ ref awaitAt: 1 put: #fork ]) ].
					inner join ].
				#done ]
			under: (BorrowRequest readOnly: control footprint).
		scope join ].
	self assert: #AccessSuspended equals: (log at: 1).
	self assert: 0 equals: (log at: 2).
	self assert: #AccessSuspended equals: (log at: 3).
	self assert: 0 equals: (ref at: 1)
]

{ #category : #tests }
AwaitAccessTest >> testACancelledWaiterLeavesTheCellAndTheBorrowAndPassesTheTurn [
	"F-34.3-218 (§4.14.2: 'cancellation accepted before the access leaves it unperformed'; ADR-019
	I.2's baton): W1, W2 and W3 wait, in this order, under a read-only borrow. W1 is
	cancelled while it waits — its task ends cancelled, the cell is unchanged, the borrower still
	holds —; W3, cancelled behind W2, leaves the order of the
	others alone. At the return W2 writes."
	| control ref flag |
	control := SharedStorage managedSize: 1 initial: 0.
	ref := control readWrite.
	flag := SharedStorage size: 2 initial: false.
	TaskScope run: [ :scope |
		| holder first second third |
		holder := self holdBorrowOf: control in: scope until: flag.
		first := Task execute: [ Processor activeProcess name: 'awaitC1'. ref awaitAt: 1 put: #c1 ].
		self waitUntil: [ self isProcessNamed: 'awaitC1' waitingOn: #access ].
		second := Task execute: [ Processor activeProcess name: 'awaitC2'. ref awaitAt: 1 put: #c2 ].
		self waitUntil: [ self isProcessNamed: 'awaitC2' waitingOn: #access ].
		third := Task execute: [ Processor activeProcess name: 'awaitC3'. ref awaitAt: 1 put: #c3 ].
		self waitUntil: [ self isProcessNamed: 'awaitC3' waitingOn: #access ].
		first cancel.
		self assert: first awaitOutcome isCancelled.
		third cancel.
		self assert: third awaitOutcome isCancelled.
		self assert: 0 equals: (ref at: 1).
		self deny: holder isSettled.
		self waitUntil: [ self isProcessNamed: 'awaitC2' waitingOn: #access ].
		flag at: 1 put: true.
		scope join.
		self assert: #c2 equals: second value ].
	self assert: #c2 equals: (ref at: 1)
]

{ #category : #rounds }
AwaitAccessTest class >> untilParked: aNumber [
	"Yield until so many accesses have arrived at the park of their wait."
	[ (RuntimeDiagnostics checkpointTrace count: [ :each | each == #awaitParked ]) >= aNumber ]
		whileFalse: [ Processor yield ]
]

{ #category : #rounds }
AwaitAccessTest class >> lentOn: aKind strangerFirst: aBoolean [
	"A child holds an exclusive borrow of a storage, lends it on as aKind says, and waits to write
	until the inner child has returned it. A stranger waits to write as well, before the child when
	aBoolean, else after it. The inner child returns the storage once both wait. Answer whether each
	wrote, and what the cell holds."
	| control storage log |
	control := SharedStorage managedSize: 1 initial: 0.
	storage := control readWrite.
	log := SharedStorage size: 2 initial: nil.
	Task execute: [
		Checkpoint await: #strangerMay.
		storage awaitAt: 1 put: #stranger.
		log at: 1 put: #wrote.
		Checkpoint reach: #strangerDone ].
	TaskScope run: [ :scope |
		scope
			fork: [ :child |
				TaskScope run: [ :within |
					within
						fork: [ :inner |
							Checkpoint reach: #lentOn.
							self untilParked: 1.
							Checkpoint reach: #strangerMay.
							self untilParked: 2.
							inner leases first return.
							nil ]
						under: (BorrowRequest perform: aKind with: child leases first footprint).
					Checkpoint await: #lentOn.
					aBoolean ifTrue: [ Checkpoint reach: #strangerMay. self untilParked: 1 ].
					storage awaitAt: 1 put: #holder.
					log at: 2 put: #wrote ].
				nil ]
			under: (BorrowRequest exclusive: control footprint delegation: #partition) ].
	Checkpoint await: #strangerDone.
	^ { log at: 1. log at: 2. storage at: 1 }
]

{ #category : #rounds }
AwaitAccessTest class >> chainWithOuterFirst: aBoolean [
	"Three children hold an exclusive borrow of one storage, each lent on from the one outside it. The
	outer one and the middle one wait to write until what each lent on has returned, the outer one
	first when aBoolean, and the inner one returns the storage once both wait. Answer whether each
	wrote, and what the cell holds."
	| control storage log |
	control := SharedStorage managedSize: 1 initial: 0.
	storage := control readWrite.
	log := SharedStorage size: 2 initial: nil.
	TaskScope run: [ :scope |
		scope
			fork: [ :outer |
				TaskScope run: [ :second |
					second
						fork: [ :middle |
							TaskScope run: [ :third |
								third
									fork: [ :inner |
										Checkpoint reach: #innerHas.
										self untilParked: 2.
										inner leases first return.
										nil ]
									under: (BorrowRequest exclusive: middle leases first footprint).
								Checkpoint await: #innerHas.
								aBoolean
									ifTrue: [ Checkpoint reach: #outerMay. self untilParked: 1 ]
									ifFalse: [ third fork: [ self untilParked: 1. Checkpoint reach: #outerMay. nil ] ].
								storage awaitAt: 1 put: #middle.
								log at: 1 put: #wrote ].
							nil ]
						under: (BorrowRequest exclusive: outer leases first footprint delegation: #partition).
					Checkpoint await: #outerMay.
					storage awaitAt: 1 put: #outer.
					log at: 2 put: #wrote ].
				nil ]
			under: (BorrowRequest exclusive: control footprint delegation: #partition) ].
	^ { log at: 1. log at: 2. storage at: 1 }
]

{ #category : #tests }
AwaitAccessTest >> testAHolderWaitsForWhatItLentOnAndNotForAStrangerBeforeIt [
	"§4.14.2: 'The wait ends when the ordinary grants that suspend the access have returned.' The
	grant that suspends the holder is the one it issued; the one that suspends the stranger is the
	holder's own, which returns only when the holder is done. So the stranger, though it began to wait
	first, must not hold the holder up: they would wait for each other for ever."
	self
		assert: { #wrote. #wrote. #stranger }
		equals: (self class lentOn: #exclusive: strangerFirst: true)
]

{ #category : #tests }
AwaitAccessTest >> testAHolderWaitsForWhatItLentOnBeforeAStranger [
	"As above, the holder having begun to wait first."
	self
		assert: { #wrote. #wrote. #stranger }
		equals: (self class lentOn: #exclusive: strangerFirst: false)
]

{ #category : #tests }
AwaitAccessTest >> testAHolderWaitsForAReadOnlyLoanAndNotForAStrangerBeforeIt [
	"As above, the storage lent on read-only: the holder's write waits, the stranger's first."
	self
		assert: { #wrote. #wrote. #stranger }
		equals: (self class lentOn: #readOnly: strangerFirst: true)
]

{ #category : #tests }
AwaitAccessTest >> testAHolderWaitsForAReadOnlyLoanBeforeAStranger [
	"As above, the storage lent on read-only, and the holder having begun to wait first."
	self
		assert: { #wrote. #wrote. #stranger }
		equals: (self class lentOn: #readOnly: strangerFirst: false)
]

{ #category : #tests }
AwaitAccessTest >> testAMiddleHolderDoesNotWaitForTheOuterOneBeforeIt [
	"§4.14.2, as for the stranger, without one: the outer holder waits for the middle one's return, so
	it must not hold up the middle one, which waits for the inner one's only."
	self
		assert: { #wrote. #wrote. #outer }
		equals: (self class chainWithOuterFirst: true)
]

{ #category : #tests }
AwaitAccessTest >> testAMiddleHolderWaitsForWhatItLentOnBeforeTheOuterOne [
	"As above, the middle holder having begun to wait first."
	self
		assert: { #wrote. #wrote. #outer }
		equals: (self class chainWithOuterFirst: false)
]

{ #category : #fixtures }
AwaitAccessTest >> whileTurnOneIsHeld: aBlock [
	"Two tasks wait to write under a read-only borrow, turnOne before turnTwo. The borrow returns, and
	turnOne, woken, is held before its access; turnTwo, which nothing suspends either, looks and
	waits behind it. Evaluate aBlock with the two tasks then; what it leaves held is released. Answer
	the storage's reference."
	| control ref flag script |
	control := SharedStorage managedSize: 1 initial: 0.
	ref := control readWrite.
	flag := SharedStorage size: 2 initial: false.
	script := ScheduleScript named: #turnOneHeld.
	script checkpoint: #awaitBeforeAccess for: 'turnOne' occurrence: 1.
	script checkpoint: #awaitParked for: 'turnTwo' occurrence: 1.
	script checkpoint: #returned.
	script checkpoint: #looked.
	script order: #returned before: #awaitParked.
	script order: #looked before: #awaitBeforeAccess.
	self runSchedule: script during: [
		TaskScope run: [ :scope |
			| first second edge |
			self holdBorrowOf: control in: scope until: flag.
			first := Task execute: [ Processor activeProcess name: 'turnOne'. ref awaitAt: 1 put: #first ].
			self waitUntil: [ self isProcessNamed: 'turnOne' waitingOn: #access ].
			second := Task execute: [ Processor activeProcess name: 'turnTwo'. ref awaitAt: 1 put: #second ].
			self waitUntil: [ self isProcessNamed: 'turnTwo' waitingOn: #checkpoint ].
			flag at: 1 put: true.
			scope join.
			self waitUntil: [ self isProcessNamed: 'turnOne' waitingOn: #checkpoint ].
			Checkpoint reach: #returned.
			self waitUntil: [ self isProcessNamed: 'turnTwo' waitingOn: #access ].
			edge := self edgeOf: 'turnTwo'.
			self assert: (edge at: 7).
			self assert: (self pidOf: 'turnOne') equals: (edge at: 6).
			self assert: 0 equals: (ref at: 1).
			aBlock value: first value: second.
			Checkpoint reach: #looked.
			self assert: #second equals: second value ] ].
	^ ref
]

{ #category : #tests }
AwaitAccessTest >> testAnAdmittedWaiterWaitsBehindAnEarlierAdmittedOne [
	"§4.14.2: 'waiting accesses to the same storage proceed in the order in which they began waiting'.
	Nothing suspends the second write any more, and the first has not been made: the second waits, its
	wait-chain edge the known one to the first, and follows it."
	| ref |
	ref := self whileTurnOneIsHeld: [ :first :second | ].
	self assert: #second equals: (ref at: 1)
]

{ #category : #tests }
AwaitAccessTest >> testAWaiterCancelledAfterItsWakePassesTheTurnOn [
	"§4.14.2: 'cancellation accepted before the access leaves it unperformed'. The first write was
	woken for its turn and is cancelled before it proceeds. It is not made, and the second, which
	waits behind it, is."
	| ref |
	ref := self whileTurnOneIsHeld: [ :first :second |
		first cancel.
		self assert: first awaitOutcome isCancelled.
		self assert: #second equals: second value ].
	self assert: #second equals: (ref at: 1)
]

{ #category : #fixtures }
AwaitAccessTest >> whileAWriteIsSuspendedAgain: script do: aBlock [
	"A write and two reads wait under an exclusive borrow, in this order. The borrow returns while the
	write is held at its park, and a read-only borrow is accepted before it looks: it finds itself
	suspended again, and the reads, which that borrow admits, are not. Evaluate aBlock with the two
	readers while the read-only borrow lives; then the borrow returns, and the write is made. script
	may hold the readers."
	| control ref flag second |
	control := SharedStorage managedSize: 1 initial: 0.
	ref := control readWrite.
	flag := SharedStorage size: 2 initial: false.
	second := SharedStorage size: 2 initial: false.
	script checkpoint: #awaitParked for: 'passedWriter' occurrence: 1.
	script checkpoint: #lentAgain.
	script order: #lentAgain before: #awaitParked.
	self runSchedule: script during: [
		TaskScope run: [ :scope |
			| holder writer readers lent |
			holder := self hold: (BorrowRequest exclusive: control footprint) in: scope until: flag.
			writer := Task execute: [ Processor activeProcess name: 'passedWriter'. ref awaitAt: 1 put: #written ].
			self waitUntil: [ self isProcessNamed: 'passedWriter' waitingOn: #checkpoint ].
			readers := { 'readerOne'. 'readerTwo' } collect: [ :name |
				| reader |
				reader := Task execute: [ Processor activeProcess name: name. ref awaitAt: 1 ].
				self waitUntil: [ self isProcessNamed: name waitingOn: #access ].
				reader ].
			flag at: 1 put: true.
			self assert: #held equals: holder value.
			lent := self hold: (BorrowRequest readOnly: control footprint) in: scope until: second.
			Checkpoint reach: #lentAgain.
			aBlock value: (readers at: 1) value: (readers at: 2).
			self deny: lent isSettled.
			self waitUntil: [ self isProcessNamed: 'passedWriter' waitingOn: #access ].
			self assert: 0 equals: (ref at: 1).
			second at: 1 put: true.
			scope join.
			self assert: #written equals: writer value ] ].
	self assert: #written equals: (ref at: 1)
]

{ #category : #tests }
AwaitAccessTest >> testReadsPassAWriteThatASecondBorrowSuspends [
	"§4.14.2: the reads began to wait after the write, but their wait has ended: a read-only borrow
	suspends no read. The write was woken for its turn; it passes the turn on when it finds itself
	suspended again. The borrower could wait for the readers, so they must not wait for its return."
	self
		whileAWriteIsSuspendedAgain: (ScheduleScript named: #readsPass)
		do: [ :one :two |
			self assert: 0 equals: one value.
			self assert: 0 equals: two value ]
]

{ #category : #tests }
AwaitAccessTest >> testAReadCancelledAfterItsWakePassesTheTurnOnPastASuspendedWrite [
	"As above, and the first read is cancelled after its wake, before it proceeds: the second one gets
	the turn, although the write at the head of the queue still waits."
	| script |
	script := ScheduleScript named: #cancelledReadPasses.
	script checkpoint: #awaitBeforeAccess for: 'readerOne' occurrence: 1.
	script checkpoint: #cancelled.
	script order: #cancelled before: #awaitBeforeAccess.
	self whileAWriteIsSuspendedAgain: script do: [ :one :two |
		self waitUntil: [ self isProcessNamed: 'readerOne' waitingOn: #checkpoint ].
		one cancel.
		self assert: one awaitOutcome isCancelled.
		self assert: 0 equals: two value.
		Checkpoint reach: #cancelled ]
]

{ #category : #rounds }
AwaitAccessTest class >> until: aString waitsOn: aKind [
	"Yield until a live process named aString is parked on a wait of aKind."
	[ RuntimeDiagnostics processes anySatisfy: [ :row |
		(row at: 2) = aString and: [ (row at: 4) == #waiting and: [ (row at: 5) == aKind ] ] ] ]
			whileFalse: [ Processor yield ]
]

{ #category : #rounds }
AwaitAccessTest class >> until: aNumber haveEndedIn: outcomes [
	"Yield until so many cells of the storage outcomes hold an outcome."
	[ ((1 to: outcomes size) count: [ :each | (outcomes at: each) notNil ]) >= aNumber ]
		whileFalse: [ Processor yield ]
]

{ #category : #probing }
AwaitAccessTest class >> outcomeOf: aSelector on: aReference [
	"#ok after one access of cell 1 by aSelector, or the class name of the error it signalled."
	^ self faultOf: [
		aSelector == #at:
			ifTrue: [ aReference at: 1 ]
			ifFalse: [ aReference perform: aSelector with: 1 with: #written ] ]
]

{ #category : #fixtures }
AwaitAccessTest >> accesses: someSelectors overtakenBy: aMode ending: aNumber lendingOn: aBoolean during: aBlock [
	"The tasks queued1, queued2, … each access the cell by their selector while an attempt lends the
	storage to a closed child. They wait for that transaction-local grant, in this order. The attempt
	ends, which gives queued1 the turn; an ordinary borrow of aMode is accepted before queued1 looks.
	The borrower waits until aNumber accesses have ended, lends the storage on inside a transaction
	when aBoolean, and only then returns it. Evaluate aBlock with the tasks while queued1 is still
	held. Answer the outcomes and what the cell holds."
	| control ref whole number outcomes script last |
	control := SharedStorage managedSize: 1 initial: 0.
	ref := control readWrite.
	whole := { control footprint }.
	number := someSelectors size.
	last := number = 1 ifTrue: [ #checkpoint ] ifFalse: [ #access ].
	outcomes := SharedStorage size: number initial: nil.
	script := ScheduleScript named: #overtakenByABorrow.
	script checkpoint: #awaitParked for: 'queued1' occurrence: 1.
	script checkpoint: #mayLook.
	script order: #mayLook before: #awaitParked.
	self runSchedule: script during: [
		| tasks |
		tasks := (1 to: number) collect: [ :index |
			| selector kind |
			selector := someSelectors at: index.
			kind := index = 2 ifTrue: [ #checkpoint ] ifFalse: [ #access ].
			Task execute: [
				Checkpoint await: #lentInTheAttempt.
				index > 1 ifTrue: [ AwaitAccessTest until: 'queued' , (index - 1) printString waitsOn: kind ].
				Processor activeProcess name: 'queued' , index printString.
				outcomes at: index put: (AwaitAccessTest outcomeOf: selector on: ref) ] ].
		Transaction atomic: [
			#(1)
				parallelDo: [ :each |
					Checkpoint reach: #lentInTheAttempt.
					AwaitAccessTest until: 'queued' , number printString waitsOn: last ]
				under: (BorrowRequest exclusiveEach: whole) ].
		TaskScope run: [ :scope |
			scope
				fork: [ :borrower |
					| mine |
					mine := { borrower leases first footprint }.
					Checkpoint reach: #borrowed.
					AwaitAccessTest until: aNumber haveEndedIn: outcomes.
					aBoolean ifTrue: [
						Transaction atomic: [
							#(1) parallelDo: [ :each | ref at: 1 put: #lentOn ] under: (BorrowRequest exclusiveEach: mine) ] ].
					nil ]
				under: (aMode == #exclusive
					ifTrue: [ BorrowRequest exclusive: control footprint delegation: #partition ]
					ifFalse: [ BorrowRequest readOnly: control footprint ]).
			Checkpoint await: #borrowed.
			aBlock value: tasks.
			Checkpoint reach: #mayLook ].
		tasks do: [ :each | each awaitOutcome ] ].
	^ { (1 to: number) asArray collect: [ :each | outcomes at: each ]. ref at: 1 }
]

{ #category : #tests }
AwaitAccessTest >> testPlainWritesThatABorrowOvertakesAreAllRefused [
	"§4.16.6: a plain access waits for a transaction-local grant, and for nothing else: 'After
	coordination, the operation is checked against the authority and storage state then applicable. It
	may succeed, or fail for an independently valid reason.' The grant has returned and an ordinary
	borrow was accepted meanwhile, so each write is refused. None may wait for the borrow: the borrower
	waits for them."
	| answer |
	answer := self
		accesses: #(at:put: at:put: at:put:)
		overtakenBy: #exclusive
		ending: 3
		lendingOn: false
		during: [ :tasks | ].
	self assert: { #AccessSuspended. #AccessSuspended. #AccessSuspended } equals: (answer at: 1).
	self assert: 0 equals: (answer at: 2)
]

{ #category : #tests }
AwaitAccessTest >> testAPlainReadBetweenTwoWritesPassesTheTurnOn [
	"As above under a read-only borrow, which suspends a write and no read: the first write is refused,
	the read is performed, and the last write is refused too."
	| answer |
	answer := self
		accesses: #(at:put: at: at:put:)
		overtakenBy: #readOnly
		ending: 3
		lendingOn: false
		during: [ :tasks | ].
	self assert: { #AccessSuspended. #ok. #AccessSuspended } equals: (answer at: 1).
	self assert: 0 equals: (answer at: 2)
]

{ #category : #tests }
AwaitAccessTest >> testAPlainWriteCancelledWithTheTurnPassesItOn [
	"As above; the first write has the turn and is cancelled before it looks. The two behind it are
	refused, one after the other."
	| answer |
	answer := self
		accesses: #(at:put: at:put: at:put:)
		overtakenBy: #exclusive
		ending: 2
		lendingOn: false
		during: [ :tasks |
			(tasks at: 1) cancel.
			self assert: (tasks at: 1) awaitOutcome isCancelled ].
	self assert: { nil. #AccessSuspended. #AccessSuspended } equals: (answer at: 1).
	self assert: 0 equals: (answer at: 2)
]

{ #category : #tests }
AwaitAccessTest >> testAWaitingWriteLetsTheBorrowerLendOnInATransaction [
	"§4.14.2: 'The wait ends when the ordinary grants that suspend the access have returned.' The write
	waited for a transaction-local grant, which holds back others over the storage (§4.16.6,
	'Progress'); now it waits for an ordinary borrow, whose holder needs such a grant before it
	returns. It must not hold that one back: they would wait for each other for ever."
	| answer |
	answer := self
		accesses: #(awaitAt:put:)
		overtakenBy: #exclusive
		ending: 0
		lendingOn: true
		during: [ :tasks | ].
	self assert: { { #ok }. #written } equals: answer
]

{ #category : #tests }
AwaitAccessTest >> testTwoWaitingWritesLetTheBorrowerLendOnInATransaction [
	"As above with two writes: each has to stop holding the grant back, so the first passes the turn
	on when it waits on for the borrow."
	| answer |
	answer := self
		accesses: #(awaitAt:put: awaitAt:put:)
		overtakenBy: #exclusive
		ending: 0
		lendingOn: true
		during: [ :tasks | ].
	self assert: { { #ok. #ok }. #written } equals: answer
]

{ #category : #tests }
AwaitAccessTest >> testWaitingWritesPassTheTurnOnToPlainOnes [
	"Both kinds in one queue: the waiting writes wait on for the borrow and pass the turn on, the plain
	ones are refused at once. The borrower waits for these, then lends on, then returns the storage."
	| answer |
	answer := self
		accesses: #(awaitAt:put: at:put: awaitAt:put: at:put:)
		overtakenBy: #exclusive
		ending: 2
		lendingOn: true
		during: [ :tasks | ].
	self assert: { #ok. #AccessSuspended. #ok. #AccessSuspended } equals: (answer at: 1).
	self assert: #written equals: (answer at: 2)
]

{ #category : #tests }
AwaitAccessTest >> testAPlainWritePassesTheTurnOnToAWaitingOne [
	"As above, the plain write first: it is refused, and the waiting one behind it stops holding back
	the borrower's lending."
	| answer |
	answer := self
		accesses: #(at:put: awaitAt:put:)
		overtakenBy: #exclusive
		ending: 1
		lendingOn: true
		during: [ :tasks | ].
	self assert: { #AccessSuspended. #ok } equals: (answer at: 1).
	self assert: #written equals: (answer at: 2)
]

{ #category : #tests }
AwaitAccessTest >> testFreeOrdinaryStrangers [
	"No schedule is forced. Strangers write with at:put: and handle AccessSuspended; the manager runs an
	attempt that lends to a closed child, then a borrower that waits for them all to have gone on."
	| control ref whole |
	control := SharedStorage managedSize: 1 initial: 0.
	ref := control readWrite.
	whole := { control footprint }.
	1 to: 30 do: [ :round |
		| gone |
		gone := SharedStorage size: 1 initial: 0.
		1 to: 6 do: [ :n |
			Task execute: [
				Checkpoint await: ('in' , round printString) asSymbol.
				[ ref at: 1 put: n ] on: AccessSuspended do: [ :e | e return: nil ].
				Transaction atomic: [ gone at: 1 put: (gone at: 1) + 1 ] ] ].
		Transaction atomic: [
			#(1)
				parallelDo: [ :i |
					Checkpoint reach: ('in' , round printString) asSymbol.
					1 to: 30 do: [ :k | Processor yield ] ]
				under: (BorrowRequest exclusiveEach: whole) ].
		TaskScope run: [ :a |
			a
				fork: [ [ (gone at: 1) = 6 ] whileFalse: [ Processor yield ] ]
				under: (BorrowRequest exclusive: control footprint) ] ]
]

{ #category : #tests }
AwaitAccessTest >> testWaitChainsFollowAWaitingAccessToItsBorrowerAndNameTheCycle [
	"ADR-019 I.4 (§31: a waiting shared-storage access is presented 'as a known dependency on the
	holders of the ordinary grants that suspend it', and 'where known dependencies form a cycle,
	the diagnostic presentation must identify the cycle'): W waits on #access under a read-only
	borrow, its wait-chain edge a known #access edge to the borrower's pid. The borrower then waits
	for W's task, closing a cycle that waitChains names; cancelling W breaks it — the borrower sees
	W cancelled, and the cell is unchanged."
	| control ref handoff |
	control := SharedStorage managedSize: 1 initial: 0.
	ref := control readWrite.
	handoff := SharedStorage size: 3 initial: nil.
	TaskScope run: [ :scope |
		| w edge chain holderPid |
		scope
			fork: [
				Processor activeProcess name: 'accessHolder'.
				handoff at: 2 put: #holding.
				[ (handoff at: 1) isNil ] whileTrue: [ Processor yield ].
				handoff at: 3 put: ([ (handoff at: 1) value. #completed ] on: Error do: [ :e | e return: #cancelled ]) ]
			under: (BorrowRequest readOnly: control footprint).
		self waitUntil: [ (handoff at: 2) = #holding ].
		w := Task execute: [ Processor activeProcess name: 'accessWaiter'. ref awaitAt: 1 put: #w ].
		self waitUntil: [ self isProcessNamed: 'accessWaiter' waitingOn: #access ].
		edge := self edgeOf: 'accessWaiter'.
		self assert: #access equals: (edge at: 3).
		self assert: (edge at: 7).
		handoff at: 1 put: w observation.
		"The borrower's row names it once it waits: a running process's record is out of its slot."
		self waitUntil: [ self isProcessNamed: 'accessHolder' waitingOn: #future ].
		holderPid := self pidOf: 'accessHolder'.
		self assert: holderPid equals: (edge at: 6).
		chain := self cycleOf: 'accessWaiter'.
		self assert: ((chain at: 1) anySatisfy: [ :each | (each at: 1) = holderPid and: [ (each at: 3) == #future ] ]).
		w cancel.
		self assert: w awaitOutcome isCancelled.
		scope join ].
	self assert: #cancelled equals: (handoff at: 3).
	self assert: 0 equals: (ref at: 1)
]

{ #category : #'tests - transactions' }
AwaitAccessTest >> testInsideATransactionAnAccessNothingSuspendsIsPerformedInTheAttempt [
	"ADR-019 I.3 (WS-A9.2b; §4.14.2: inside a transaction 'reads and writes participate in the
	transaction's coherent view and atomic publication'): inside Transaction atomic: the waiting
	forms are validated as at: and at:put: are and, with no grant to suspend them, performed as
	the attempt's at: and at:put: perform them — the write buffered for the commit, which another
	process does not see before it (the script holds the attempt at #atomicBeforeCommit while
	the test reads the cell), the reads in the attempt's view, its own write included. A failed
	validation signals inside the attempt and crosses its boundary; the cell keeps the committed
	value, and nothing retries."
	| control ref script |
	control := SharedStorage managedSize: 2 initial: 0.
	ref := control readWrite.
	ref at: 2 put: 3.
	script := ScheduleScript named: #awaitInsideCommits.
	script checkpoint: #atomicBeforeCommit for: 'awaitInside' occurrence: 1.
	script checkpoint: #peeked.
	script order: #peeked before: #atomicBeforeCommit.
	self runSchedule: script during: [ | task |
		task := [
			Processor activeProcess name: 'awaitInside'.
			Transaction atomic: [
				ref awaitAt: 1 put: 5.
				(ref awaitAt: 1) + (ref readOnly awaitAt: 2) ] ] future.
		Checkpoint await: #atomicBeforeCommit.
		self assert: 0 equals: (ref at: 1).
		Checkpoint reach: #peeked.
		self assert: 8 equals: task value ].
	self assert: 5 equals: (ref at: 1).
	self should: [ Transaction atomic: [ ref awaitAt: 3 ] ] raise: SubscriptOutOfBounds.
	self
		assert: #OwnershipError
		equals: (AwaitAccessTest faultOf: [ Transaction atomic: [ ref readOnly awaitAt: 1 put: 6 ] ]).
	self
		should: [ Transaction atomic: [ ref awaitAt: 1 put: OrderedCollection new ] ]
		raise: BoundaryViolation.
	self assert: 5 equals: (ref at: 1).
	self assert: 0 equals: (self arrivalsAt: #atomicRetrying)
]

{ #category : #'tests - transactions' }
AwaitAccessTest >> testInsideATransactionAtAndAtPutUnderABorrowSignalAccessSuspended [
	"ADR-019 I.3's first sentence (§4.14.2 'Suspended access', §4.15.6): inside Transaction
	atomic: at: and at:put: under a suspending ordinary grant signal AccessSuspended inside the
	attempt — a handler inside receives it and the attempt goes on and commits; unhandled, it
	crosses the boundary as AccessSuspended. A child's exclusive borrow suspends the test's read
	and write, a read-only one its write and no read. Nothing retries, and the cell is
	unchanged."
	| control ref exclusiveFlag sharedFlag |
	control := SharedStorage managedSize: 1 initial: 0.
	ref := control readWrite.
	exclusiveFlag := SharedStorage size: 2 initial: false.
	sharedFlag := SharedStorage size: 2 initial: false.
	TaskScope run: [ :scope |
		self hold: (BorrowRequest exclusive: control footprint) in: scope until: exclusiveFlag.
		self
			assert: #suspended
			equals: (Transaction atomic: [ [ ref at: 1 ] on: AccessSuspended do: [ :e | e return: #suspended ] ]).
		self
			assert: #AccessSuspended
			equals: (AwaitAccessTest faultOf: [ Transaction atomic: [ ref at: 1 put: 5 ] ]).
		exclusiveFlag at: 1 put: true.
		scope join ].
	TaskScope run: [ :scope |
		self holdBorrowOf: control in: scope until: sharedFlag.
		self
			assert: #AccessSuspended
			equals: (AwaitAccessTest faultOf: [ Transaction atomic: [ ref at: 1 put: 6 ] ]).
		self assert: 0 equals: (Transaction atomic: [ ref at: 1 ]).
		sharedFlag at: 1 put: true.
		scope join ].
	self assert: 0 equals: (ref at: 1).
	self assert: 0 equals: (self arrivalsAt: #atomicRetrying)
]

{ #category : #'tests - transactions' }
AwaitAccessTest >> testInsideATransactionTheBorrowerAndItsForkAreSuspendedAtOnce [
	"ADR-019 I.3 (§4.14.2's at-once rule inside a transaction): a child holding a read-only borrow
	of the storage, and then a fork of its own scope, write it with awaitAt:put: inside
	Transaction atomic: — each gets AccessSuspended inside its attempt at once, which a handler
	there receives, and nothing retries or waits —, while the borrower's awaitAt: reads at once
	inside its attempt, a read-only borrow suspending no read. The cell is unchanged."
	| control ref log |
	control := SharedStorage managedSize: 1 initial: 0.
	ref := control readWrite.
	log := SharedStorage size: 3 initial: nil.
	TaskScope run: [ :scope |
		scope
			fork: [
				log at: 1 put: (Transaction atomic: [ AwaitAccessTest faultOf: [ ref awaitAt: 1 put: #borrower ] ]).
				log at: 2 put: (Transaction atomic: [ ref awaitAt: 1 ]).
				TaskScope run: [ :inner |
					inner fork: [
						log
							at: 3
							put: (Transaction atomic: [ AwaitAccessTest faultOf: [ ref awaitAt: 1 put: #fork ] ]) ].
					inner join ].
				#done ]
			under: (BorrowRequest readOnly: control footprint).
		scope join ].
	self assert: #AccessSuspended equals: (log at: 1).
	self assert: 0 equals: (log at: 2).
	self assert: #AccessSuspended equals: (log at: 3).
	self assert: 0 equals: (ref at: 1).
	self assert: 0 equals: (self arrivalsAt: #atomicRetrying)
]

{ #category : #'tests - transactions' }
AwaitAccessTest >> testABorrowRollsTheAttemptBackToWaitAtItsRetryPointUntilTheReturn [
	"ADR-019 I.3 (WS-A9.2b; §4.14.2: 'Inside a transaction, a waiting access follows the
	transaction's coordination and recovery rules'; §16.5, §16.6): inside Transaction atomic:,
	awaitAt:put: under a child's read-only borrow neither waits in the attempt nor signals. The
	attempt rolls back — its increment of an owned counter undone, its buffered write of another
	storage never published —, arrives at #atomicRetrying and waits at its retry point, which
	RuntimeDiagnostics processes reports as a wait on #access, the borrow unaffected. At the
	borrow's return it re-executes from its start, performs the access once and commits: the
	block began twice and passed the access once, and the counter, incremented in each attempt,
	is 1. Since slice WS-E11 RuntimeDiagnostics transactions counts the rollback as a retry that
	waits (ADR-019 N as amended): retries and waits one more at least, and a commit."
	| control ref other flag before after |
	before := RuntimeDiagnostics transactions.
	control := SharedStorage managedSize: 1 initial: 0.
	ref := control readWrite.
	other := SharedStorage size: 1 initial: 0.
	flag := SharedStorage size: 2 initial: false.
	TaskScope run: [ :scope |
		| holder task |
		holder := self holdBorrowOf: control in: scope until: flag.
		task := Task execute: [ | owned |
			Processor activeProcess name: 'awaitRetrying'.
			owned := Array with: 0.
			Transaction atomic: [
				owned at: 1 put: (owned at: 1) + 1.
				other at: 1 put: #tentative.
				Checkpoint reach: #beforeAwait.
				ref awaitAt: 1 put: #retried.
				Checkpoint reach: #afterAwait.
				owned at: 1 ] ].
		self waitUntil: [ self isProcessNamed: 'awaitRetrying' waitingOn: #access ].
		self assert: 1 equals: (self arrivalsAt: #atomicRetrying).
		self assert: 1 equals: (self arrivalsAt: #beforeAwait).
		self assert: 0 equals: (other at: 1).
		self assert: 0 equals: (ref at: 1).
		self deny: holder isSettled.
		flag at: 1 put: true.
		self assert: 1 equals: task value.
		scope join ].
	self assert: #retried equals: (ref at: 1).
	self assert: #tentative equals: (other at: 1).
	self assert: 2 equals: (self arrivalsAt: #beforeAwait).
	self assert: 1 equals: (self arrivalsAt: #afterAwait).
	self assert: 1 equals: (self arrivalsAt: #atomicRetrying).
	after := RuntimeDiagnostics transactions.
	self assert: (after at: 2) >= ((before at: 2) + 1).
	self assert: (after at: 4) >= ((before at: 4) + 1).
	self assert: (after at: 1) >= ((before at: 1) + 1)
]

{ #category : #'tests - transactions' }
AwaitAccessTest >> testATransactionThatWaitsForABorrowLetsTheBorrowerLendOn [
	"As testAWaitingWriteLetsTheBorrowerLendOnInATransaction, the write inside a transaction. Its first
	attempt met the transaction-local grant of another transaction, for whose footprint it is
	registered with its age (ADR-020 I.5); its second one finds the storage borrowed and waits at its
	retry point. The borrower's transaction is the younger one and must not wait for it."
	| control ref whole script |
	control := SharedStorage managedSize: 1 initial: 0.
	ref := control readWrite.
	whole := { control footprint }.
	script := ScheduleScript named: #retriesUnderABorrow.
	script checkpoint: #atomicEntered for: 'retrying' occurrence: 2.
	script checkpoint: #borrowed.
	script order: #borrowed before: #atomicEntered.
	self runSchedule: script during: [
		| writer |
		writer := Task execute: [
			Checkpoint await: #lentInTheAttempt.
			Processor activeProcess name: 'retrying'.
			Transaction atomic: [ ref awaitAt: 1 put: #written. #committed ] ].
		Transaction atomic: [
			#(1)
				parallelDo: [ :each |
					Checkpoint reach: #lentInTheAttempt.
					AwaitAccessTest until: 'retrying' waitsOn: #access ]
				under: (BorrowRequest exclusiveEach: whole) ].
		TaskScope run: [ :scope |
			scope
				fork: [ :borrower |
					| mine |
					mine := { borrower leases first footprint }.
					Checkpoint reach: #borrowed.
					AwaitAccessTest until: 'retrying' waitsOn: #access.
					Transaction atomic: [
						#(1) parallelDo: [ :each | ref at: 1 put: #lentOn ] under: (BorrowRequest exclusiveEach: mine) ].
					nil ]
				under: (BorrowRequest exclusive: control footprint delegation: #partition) ].
		self assert: #committed equals: writer value ].
	self assert: #written equals: (ref at: 1)
]

{ #category : #'tests - transactions' }
AwaitAccessTest >> testAnAttemptWaitsOutsideTheQueueWhoseWaitersKeepTheirOrder [
	"ADR-019 I.3 (§4.14.2: waiting accesses proceed in the order they began waiting): an attempt
	never takes a ticket of the storage's FIFO. W1 queues awaitAt:put: under a read-only borrow,
	then a transaction's awaitAt: 2 put: waits at its retry point, then W2 queues — all three
	wait on #access. At the borrow's return W1 and then W2 write cell 1 in the order they began
	waiting, the attempt between them taking no turn, and the attempt re-executes and commits
	its write of cell 2."
	| control ref flag |
	control := SharedStorage managedSize: 2 initial: 0.
	ref := control readWrite.
	flag := SharedStorage size: 2 initial: false.
	TaskScope run: [ :scope |
		| first attempt second |
		self holdBorrowOf: control in: scope until: flag.
		first := Task execute: [ Processor activeProcess name: 'fifoW1'. ref awaitAt: 1 put: #w1 ].
		self waitUntil: [ self isProcessNamed: 'fifoW1' waitingOn: #access ].
		attempt := Task execute: [
			Processor activeProcess name: 'fifoAttempt'.
			Transaction atomic: [ ref awaitAt: 2 put: #t ] ].
		self waitUntil: [ self isProcessNamed: 'fifoAttempt' waitingOn: #access ].
		second := Task execute: [ Processor activeProcess name: 'fifoW2'. ref awaitAt: 1 put: #w2 ].
		self waitUntil: [ self isProcessNamed: 'fifoW2' waitingOn: #access ].
		self assert: 0 equals: (ref at: 1).
		self assert: 0 equals: (ref at: 2).
		flag at: 1 put: true.
		scope join.
		self assert: #w1 equals: first value.
		self assert: #t equals: attempt value.
		self assert: #w2 equals: second value ].
	self assert: #w2 equals: (ref at: 1).
	self assert: #t equals: (ref at: 2)
]

{ #category : #'tests - transactions' }
AwaitAccessTest >> testARetriedAttemptThatNoLongerAwaitsStrandsNothing [
	"ADR-019 I.3: 'a retried attempt — which may not repeat its awaitAt: at all — can strand no
	queue'. A transaction writes cell 1 with awaitAt:put: only while a switch holds true: under a
	read-only borrow it waits at its retry point, and a writer queues in the storage's FIFO after
	it. The test turns the switch off and lets the borrow return: the attempt re-executes, skips
	the access and commits, the writer — the FIFO's head, the attempt holding no ticket — writes,
	and a later awaitAt:put: performs at once."
	| control ref flag switch |
	control := SharedStorage managedSize: 1 initial: 0.
	ref := control readWrite.
	flag := SharedStorage size: 2 initial: false.
	switch := SharedStorage size: 1 initial: true.
	TaskScope run: [ :scope |
		| attempt writer |
		self holdBorrowOf: control in: scope until: flag.
		attempt := Task execute: [
			Processor activeProcess name: 'strandAttempt'.
			Transaction atomic: [
				(switch at: 1)
					ifTrue: [ ref awaitAt: 1 put: #attempt. #wrote ]
					ifFalse: [ #skipped ] ] ].
		self waitUntil: [ self isProcessNamed: 'strandAttempt' waitingOn: #access ].
		writer := Task execute: [ Processor activeProcess name: 'strandWriter'. ref awaitAt: 1 put: #writer ].
		self waitUntil: [ self isProcessNamed: 'strandWriter' waitingOn: #access ].
		switch at: 1 put: false.
		flag at: 1 put: true.
		scope join.
		self assert: #skipped equals: attempt value.
		self assert: #writer equals: writer value ].
	self assert: #writer equals: (ref at: 1).
	self assert: #again equals: (ref awaitAt: 1 put: #again).
	self assert: 1 equals: (self arrivalsAt: #atomicRetrying)
]

{ #category : #'tests - transactions' }
AwaitAccessTest >> testCancellationWhileWaitingAtTheRetryPointEndsTheTransactionAtItsEntryState [
	"ADR-019 I.3, B.6 (§8.7, §16.5, §16.7.2): a transaction waiting at its retry point for a
	borrow's return is cancelled there: the request wakes it and the retry point delivers it, so
	the task ends cancelled, no further attempt begins (#atomicEntered once), and the outer
	ensure: block, below the boundary, finds the owned slot the attempt wrote at its entry value.
	The borrow is unaffected and the cell unchanged; a writer that queues afterwards writes at
	the return. Since slice WS-E11 (RV-E11's finding) RuntimeDiagnostics transactions counts the
	transaction's end as an abort by a cancellation, beside its retry that waited."
	| control ref flag report before var after |
	before := RuntimeDiagnostics transactions.
	control := SharedStorage managedSize: 1 initial: 0.
	ref := control readWrite.
	flag := SharedStorage size: 2 initial: false.
	report := SharedStorage size: 1 initial: nil.
	TaskScope run: [ :scope |
		| holder task writer |
		holder := self holdBorrowOf: control in: scope until: flag.
		task := Task execute: [ | owned |
			Processor activeProcess name: 'cancelledRetry'.
			owned := Array with: #entry.
			[ Transaction atomic: [
				owned at: 1 put: #tentative.
				ref awaitAt: 1 put: #cancelled ] ]
				ensure: [ report at: 1 put: (owned at: 1) ] ].
		self waitUntil: [ self isProcessNamed: 'cancelledRetry' waitingOn: #access ].
		task cancel.
		self assert: task awaitOutcome isCancelled.
		after := RuntimeDiagnostics transactions.
		self assert: #entry equals: (report at: 1).
		self assert: 0 equals: (ref at: 1).
		self deny: holder isSettled.
		writer := Task execute: [ Processor activeProcess name: 'afterCancel'. ref awaitAt: 1 put: #writer ].
		self waitUntil: [ self isProcessNamed: 'afterCancel' waitingOn: #access ].
		flag at: 1 put: true.
		scope join.
		self assert: #writer equals: writer value ].
	self assert: #writer equals: (ref at: 1).
	self assert: 1 equals: (self arrivalsAt: #atomicEntered).
	self assert: 1 equals: (self arrivalsAt: #atomicRetrying).
	self assert: (after at: 4) >= ((before at: 4) + 1).
	self assert: (after at: 7) >= ((before at: 7) + 1).
	self assert: (after at: 5) >= ((before at: 5) + 1)
]

{ #category : #'tests - transactions' }
AwaitAccessTest >> testWaitChainsFollowAnAttemptWaitingAtItsRetryPointToTheBorrower [
	"ADR-019 I.4 for I.3 (§31): a transaction waiting at its retry point for a borrow's return is
	reported waiting on #access, and its wait-chain edge is a known #access edge to the borrower.
	The borrower then waits for the transaction's task, closing a cycle that waitChains names;
	cancelling the task at its retry point breaks it, and the cell is unchanged."
	| control ref handoff |
	control := SharedStorage managedSize: 1 initial: 0.
	ref := control readWrite.
	handoff := SharedStorage size: 3 initial: nil.
	TaskScope run: [ :scope |
		| w edge chain holderPid |
		scope
			fork: [
				Processor activeProcess name: 'retryHolder'.
				handoff at: 2 put: #holding.
				[ (handoff at: 1) isNil ] whileTrue: [ Processor yield ].
				handoff at: 3 put: ([ (handoff at: 1) value. #completed ] on: Error do: [ :e | e return: #cancelled ]) ]
			under: (BorrowRequest readOnly: control footprint).
		self waitUntil: [ (handoff at: 2) = #holding ].
		w := Task execute: [
			Processor activeProcess name: 'retryWaiter'.
			Transaction atomic: [ ref awaitAt: 1 put: #w ] ].
		self waitUntil: [ self isProcessNamed: 'retryWaiter' waitingOn: #access ].
		edge := self edgeOf: 'retryWaiter'.
		self assert: #access equals: (edge at: 3).
		self assert: (edge at: 7).
		handoff at: 1 put: w observation.
		self waitUntil: [ self isProcessNamed: 'retryHolder' waitingOn: #future ].
		holderPid := self pidOf: 'retryHolder'.
		self assert: holderPid equals: (edge at: 6).
		chain := self cycleOf: 'retryWaiter'.
		self assert: ((chain at: 1) anySatisfy: [ :each | (each at: 1) = holderPid and: [ (each at: 3) == #future ] ]).
		w cancel.
		self assert: w awaitOutcome isCancelled.
		scope join ].
	self assert: #cancelled equals: (handoff at: 3).
	self assert: 0 equals: (ref at: 1)
]
