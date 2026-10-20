"Suspended and waiting shared-storage access (spec §4.11.4, §4.14.2, §4.15.6, §31; ADR-019 I.1,
I.2, I.4; WS-A9.1, WS-A9.2). An access whose authority a live ordinary grant suspends signals
AccessSuspended, the refinement of OwnershipError that every OwnershipError handler receives,
and an access without authority signals OwnershipError itself (F-34.3-215's assertions). The
waiting forms awaitAt: and awaitAt:put: are validated as at: and at:put: are and performed at once
when nothing suspends them; under a suspending borrow they queue in the order they began waiting
(RuntimeDiagnostics processes reports #access), and the borrow's return lets the first one
revalidate and perform, which passes the turn on (F-34.3-216's two orders); the borrower and its
own fork are refused at once (F-34.3-217); a waiter cancelled while it waits leaves the cell, the
borrow and the order of the others alone (F-34.3-218); waitChains follows a waiting access to the
borrower and names the cycle a borrower waiting for the waiter closes (I.4). The rows' tests are
Conformance-SharedAccess's (WS-D5); these cover their assertions until they run. The waiters are
independent tasks named for the diagnostics; children and tasks report through SharedStorage
cells and the class-side faultOf:, never through the test case, which is process-owned and
crosses no boundary."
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
	"The pid of the live process named aString."
	^ (RuntimeDiagnostics processes detect: [ :row | (row at: 2) = aString ]) at: 1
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
AwaitAccessTest >> edgeOf: aString [
	"The wait-chain edge of the process named aString."
	| pid |
	pid := self pidOf: aString.
	^ ((self chainOf: aString) at: 1) detect: [ :edge | (edge at: 1) = pid ]
]

{ #category : #fixtures }
AwaitAccessTest >> holdBorrowOf: aControl in: aScope until: aFlag [
	"Fork a child of aScope that holds a read-only borrow of aControl's storage until cell 1 of
	aFlag holds true, and answer its ScopedResult once it holds (cell 2 of aFlag says so)."
	| holder |
	holder := aScope
		fork: [
			Processor activeProcess name: 'awaitHolder'.
			aFlag at: 2 put: true.
			[ aFlag at: 1 ] whileFalse: [ Processor yield ].
			#held ]
		under: (BorrowRequest readOnly: aControl footprint).
	self waitUntil: [ aFlag at: 2 ].
	^ holder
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
	I.2's baton): W1 heads the queue, W2 and W3 wait behind it under a read-only borrow. W1 is
	cancelled while it waits — its task ends cancelled, the cell is unchanged, the borrower still
	holds, and the turn passes to W2 —; W3, cancelled behind the head, leaves the order of the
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
		chain := self chainOf: 'accessWaiter'.
		self assert: (chain at: 2).
		self assert: ((chain at: 1) anySatisfy: [ :each | (each at: 1) = holderPid and: [ (each at: 3) == #future ] ]).
		w cancel.
		self assert: w awaitOutcome isCancelled.
		scope join ].
	self assert: #cancelled equals: (handoff at: 3).
	self assert: 0 equals: (ref at: 1)
]
