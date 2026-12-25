"The suspended and waiting access rows of §34.3 (D23; spec §4.11.4, §4.14.2, §4.15.6, §4.16.6;
ADR-019 I, P, Q.1): AccessSuspended for authority a live ordinary grant suspends, told apart from
missing authority and received by OwnershipError handlers (F-34.3-215); waiting writes under a
read-only borrow proceeding, revalidated, in the order they began waiting once the borrow returns
(F-34.3-216, orders waitingWritersInOrder and waiterRevalidates), and a waiting read that does not
wait behind them (F-34.3-435); a waiting access whose
suspending grant its own execution or a structured ancestor holds failing at once (F-34.3-217);
and a waiting write cancelled while queued (F-34.3-218, order cancelWaitingWrite); and the waiting
accesses of a transaction, published with it (F-34.3-446, order waitingAccessInATransaction). The writers
are tasks named after their role (awaitWrite:into:named:); the scripts bind #awaitParked and
#awaitBeforeAccess by role and occurrence, and #leaseReturned of the holder's return.
Written by WS-D5's round 1; F-34.3-215 runs since WS-A9.1, the waiting forms since WS-A9.2."
Class {
	#name : #ConformanceSuspendedAccessTest,
	#superclass : #ConformanceSharedAccessCase,
	#category : 'Conformance-SharedAccess'
}

{ #category : #tasks }
ConformanceSuspendedAccessTest class >> awaitWrite: aValue into: aReference named: aString [
	"A waiting writer: name the process aString, arrive at #writerBegins216 (where a script may
	hold the second writer) and write aValue into cell 1 of aReference with awaitAt:put:."
	Processor activeProcess name: aString.
	Checkpoint reach: #writerBegins216.
	aReference awaitAt: 1 put: aValue.
	^ aValue
]

{ #category : #tasks }
ConformanceSuspendedAccessTest class >> awaitWriteUnderOwnBorrowInto: aReference log: aLog [
	"F-34.3-217's child, which holds a read-only borrow of aReference's storage: its own waiting
	write, logged as the fault it ended with, a waiting read, which its borrow does not suspend,
	and its fork's waiting write."
	| inner |
	ConformanceSharedAccessCase
		logEntry: (ConformanceSharedAccessCase faultOf: [ aReference awaitAt: 1 put: #child ])
		in: aLog.
	ConformanceSharedAccessCase logEntry: (aReference awaitAt: 1) in: aLog.
	inner := TaskScope run: [ :scope |
		| grandchild |
		grandchild := scope fork: [ ConformanceSharedAccessCase faultOf: [ aReference awaitAt: 1 put: #grandchild ] ].
		scope join.
		grandchild value ].
	ConformanceSharedAccessCase logEntry: inner in: aLog.
	^ #done
]

{ #category : #tests }
ConformanceSuspendedAccessTest >> testASuspendedAccessIsAnOwnershipErrorOfItsOwnKind [
	<conforms: 'F-34.3-215'>
	| region data other holder part held log flag |
	"§34.3 'an ordinary access suspended by an ordinary grant signaling AccessSuspended,
	distinguishable from missing authority and received by an OwnershipError handler' (§4.11.4,
	§4.15.4, §4.15.6; ADR-019 I.1): the owner lends the subregion holding data exclusively. While
	the child holds it, the owner's retained alias faults with AccessSuspended — the owner's
	authority is present and suspended: with the grant removed the access would be admitted —,
	which an OwnershipError handler receives. The child reaches other, an object of a subregion
	nobody lent it, through data: its access faults with OwnershipError, authority it never had,
	and not AccessSuspended. So does a second child's access to data itself, which is lent, but not
	to that child, which found it in an object it has borrowed. The owner's access to other works
	meanwhile, and after the children settled the owner reads and writes data again."
	region := OwnedRegion create.
	data := region allocateDuring: [ Array new: 2 ].
	other := region allocateDuring: [ Array new: 1 ].
	data at: 1 put: other.
	holder := region allocateDuring: [ Array with: data ].
	part := region registerSubregionContaining: (Array with: data).
	region registerSubregionContaining: (Array with: other).
	held := region registerSubregionContaining: (Array with: holder).
	log := self newLog.
	flag := self newFlag.
	TaskScope run: [ :scope |
		scope
			fork: [
				| reached |
				reached := data at: 1.
				ConformanceSharedAccessCase logEntry: (ConformanceSharedAccessCase faultOf: [ reached at: 1 ]) in: log.
				ConformanceSharedAccessCase logEntry: #holding in: log.
				ConformanceSharedAccessCase waitForFlag: flag.
				#done ]
			under: (BorrowRequest exclusive: part).
		self waitUntil: [ (self entriesOf: log) includes: #holding ].
		self assert: #AccessSuspended equals: (ConformanceSharedAccessCase faultOf: [ data at: 1 ]).
		self
			assert: #AccessSuspended
			equals: ([ data at: 2 put: #owner. #written ] on: OwnershipError do: [ :e | e return: e class name asSymbol ]).
		self assert: ([ data at: 1. false ] on: OwnershipError do: [ :e | e return: (e isKindOf: OwnershipError) ]).
		other at: 1 put: #ownerWrites.
		self assert: #ownerWrites equals: (other at: 1).
		scope
			fork: [
				ConformanceSharedAccessCase
					logEntry: (ConformanceSharedAccessCase faultOf: [ (holder at: 1) at: 1 ])
					in: log ]
			under: (BorrowRequest readOnly: held).
		self waitUntil: [ (self entriesOf: log) size = 3 ].
		flag at: 1 put: 1.
		scope join ].
	self assert: { #OwnershipError. #holding. #OwnershipError } equals: (self entriesOf: log).
	self assert: (data at: 1) == other.
	self assert: (data at: 2) isNil.
	data at: 2 put: #owner.
	self assert: #owner equals: (data at: 2)
]

{ #category : #tests }
ConformanceSuspendedAccessTest >> testAWriteUnderAReadOnlyBorrowIsSuspended [
	<conforms: 'F-34.3-215'>
	| control writer reader log flag |
	"§34.3 the same distinction for shared storage (§4.14.2 'Suspended access', §4.14.3; ADR-019
	I.1): while a child holds a read-only borrow of a storage's footprint, a write through the
	manager's read-write reference — here and in a future — faults with AccessSuspended, which an
	OwnershipError handler receives, and reads proceed; a write through a read-only reference is
	OwnershipError — the capability lacks the authority, grant or not —, never AccessSuspended.
	After the child settled the manager writes again."
	control := SharedStorage managedSize: 1 initial: 0.
	writer := control readWrite.
	reader := writer readOnly.
	log := self newLog.
	flag := self newFlag.
	TaskScope run: [ :scope |
		scope
			fork: [
				ConformanceSharedAccessCase logEntry: #holding in: log.
				ConformanceSharedAccessCase waitForFlag: flag.
				#done ]
			under: (BorrowRequest readOnly: control footprint).
		self waitUntil: [ (self entriesOf: log) includes: #holding ].
		self assert: #AccessSuspended equals: (ConformanceSharedAccessCase faultOf: [ writer at: 1 put: 1 ]).
		self assert: #AccessSuspended equals: [ ConformanceSharedAccessCase faultOf: [ writer at: 1 put: 2 ] ] future value.
		self
			assert: #AccessSuspended
			equals: ([ writer at: 1 put: 3. #written ] on: OwnershipError do: [ :e | e return: e class name asSymbol ]).
		self assert: #OwnershipError equals: (ConformanceSharedAccessCase faultOf: [ reader at: 1 put: 4 ]).
		self assert: 0 equals: (writer at: 1).
		self assert: 0 equals: (reader at: 1).
		flag at: 1 put: 1.
		scope join ].
	writer at: 1 put: 5.
	self assert: 5 equals: (reader at: 1)
]

{ #category : #tests }
ConformanceSuspendedAccessTest >> testWaitingWritesProceedInTheOrderTheyBeganWaiting [
	<conforms: 'F-34.3-216'>
	<conforms: 'F-34.3-435'>
	| control writer log flag script var first var second |
	"§34.3 'a waiting shared-storage write suspended by an ordinary read-only borrow proceeding,
	revalidated, once the borrow returns, waiting writes proceeding in the order they began
	waiting', order waitingWritersInOrder (§4.14.2; ADR-019 I.2): while a child holds a read-only
	borrow of a storage, task W1 and then task W2 — the script lets W2 begin only after W1 has
	queued (#awaitParked) — write the storage's cell with awaitAt:put:, and both wait (#access)
	with the cell unchanged. A waiting read of the cell, which no read-only borrow suspends, is
	performed at once though writers wait (F-34.3-435). The child's settlement returns the borrow
	(#leaseReturned): W1 is woken, revalidates and writes, and its exit passes the turn to W2, which
	writes after it — the cell ends with W2's value; each write ran once (two #awaitBeforeAccess)
	and nothing raised."
	control := SharedStorage managedSize: 1 initial: #initial.
	writer := control readWrite.
	log := self newLog.
	flag := self newFlag.
	script := ScheduleScript named: #waitingWritersInOrder.
	script checkpoint: #awaitParked for: 'w1of216' occurrence: 1.
	script checkpoint: #writerBegins216 for: 'w2of216'.
	script order: #awaitParked before: #writerBegins216.
	script checkpoint: #leaseReturned for: 'holder216'.
	self runSchedule: script during: [
		TaskScope run: [ :scope |
			scope
				fork: [
					Processor activeProcess name: 'holder216'.
					ConformanceSharedAccessCase logEntry: #holding in: log.
					ConformanceSharedAccessCase waitForFlag: flag.
					#held ]
				under: (BorrowRequest readOnly: control footprint).
			self waitUntil: [ (self entriesOf: log) includes: #holding ].
			first := Task execute: [ ConformanceSuspendedAccessTest awaitWrite: #w1 into: writer named: 'w1of216' ].
			second := Task execute: [ ConformanceSuspendedAccessTest awaitWrite: #w2 into: writer named: 'w2of216' ].
			self waitUntil: [
				(self isProcessNamed: 'w1of216' waitingOn: #access)
					and: [ self isProcessNamed: 'w2of216' waitingOn: #access ] ].
			self assert: #initial equals: (writer at: 1).
			self assert: #initial equals: (writer awaitAt: 1).
			flag at: 1 put: 1.
			scope join ].
		self assert: #w1 equals: first observation value.
		self assert: #w2 equals: second observation value ].
	self assert: #w2 equals: (writer at: 1).
	self assert: 2 equals: (self arrivalsAt: #awaitBeforeAccess)
]

{ #category : #tests }
ConformanceSuspendedAccessTest >> testAWaiterRevalidatesAndWaitsAgainForANewBorrow [
	<conforms: 'F-34.3-216'>
	| control writer log flagA flagB script var waiter |
	"§34.3 the same row, order waiterRevalidates (§4.14.2: 'before its linearization point, the
	access revalidates ... the grants then live'; §4.16.6 'Revalidation after suspension';
	ADR-019 I.2, P): W1 waits under child A's read-only borrow. A's return wakes W1, which
	revalidates and arrives at #awaitBeforeAccess, where the script holds it (its first
	arrival) while the test forks child B under a second read-only borrow of the storage.
	Released, W1 re-executes its access from the start, finds B's grant suspending it and waits
	again — its second #awaitParked — without writing; once B's borrow returns W1 writes."
	control := SharedStorage managedSize: 1 initial: #initial.
	writer := control readWrite.
	log := self newLog.
	flagA := self newFlag.
	flagB := self newFlag.
	script := ScheduleScript named: #waiterRevalidates.
	script checkpoint: #awaitBeforeAccess for: 'w1of216b' occurrence: 1.
	script checkpoint: #secondBorrowAccepted216.
	script order: #secondBorrowAccepted216 before: #awaitBeforeAccess.
	script checkpoint: #awaitParked for: 'w1of216b' occurrence: 2.
	self runSchedule: script during: [
		TaskScope run: [ :scope |
			scope
				fork: [
					ConformanceSharedAccessCase logEntry: #aHolding in: log.
					ConformanceSharedAccessCase waitForFlag: flagA.
					#a ]
				under: (BorrowRequest readOnly: control footprint).
			self waitUntil: [ (self entriesOf: log) includes: #aHolding ].
			waiter := Task execute: [ ConformanceSuspendedAccessTest awaitWrite: #w1 into: writer named: 'w1of216b' ].
			self waitUntil: [ self isProcessNamed: 'w1of216b' waitingOn: #access ].
			flagA at: 1 put: 1.
			Checkpoint await: #awaitBeforeAccess.
			scope
				fork: [
					ConformanceSharedAccessCase waitForFlag: flagB.
					#b ]
				under: (BorrowRequest readOnly: control footprint).
			Checkpoint reach: #secondBorrowAccepted216.
			self waitUntil: [
				(self arrivalsAt: #awaitParked) >= 2
					and: [ self isProcessNamed: 'w1of216b' waitingOn: #access ] ].
			self assert: #initial equals: (writer at: 1).
			flagB at: 1 put: 1.
			scope join ].
		self assert: #w1 equals: waiter observation value ].
	self assert: #w1 equals: (writer at: 1)
]

{ #category : #tests }
ConformanceSuspendedAccessTest >> testAWaiterHoldingTheSuspendingGrantFailsAtOnce [
	<conforms: 'F-34.3-217'>
	| control writer log |
	"§34.3 'a waiting access whose suspending grant is held by the waiting execution or one of its
	structured ancestors signaling AccessSuspended at once' (§4.14.2; ADR-019 I.2): a child
	holding a read-only borrow of a storage writes it with awaitAt:put:, and so does a fork of the
	child's own scope. The grant returns only when the child settles, which waits for both, so
	each access signals AccessSuspended at once — neither waits, nothing is queued (no
	#awaitParked) — and the cell keeps its value. The child's waiting read is performed at once: a
	read-only borrow suspends no read."
	control := SharedStorage managedSize: 1 initial: #initial.
	writer := control readWrite.
	log := self newLog.
	TaskScope run: [ :scope |
		scope
			fork: [ ConformanceSuspendedAccessTest awaitWriteUnderOwnBorrowInto: writer log: log ]
			under: (BorrowRequest readOnly: control footprint).
		scope join ].
	self assert: { #AccessSuspended. #initial. #AccessSuspended } equals: (self entriesOf: log).
	self assert: 0 equals: (self arrivalsAt: #awaitParked).
	self assert: #initial equals: (writer at: 1)
]

{ #category : #tests }
ConformanceSuspendedAccessTest >> testACancelledWaitingWriteLeavesTheCellAndTheHolderAlone [
	<conforms: 'F-34.3-218'>
	| control writer log flag script var first var second |
	"§34.3 'cancellation of a waiting access leaving the slot unchanged and the suspending grant
	unaffected', order cancelWaitingWrite (§4.14.2: 'cancellation accepted before the access
	leaves it unperformed'; ADR-019 I.2): while a child holds a read-only borrow, task W1 begins a
	waiting write and is held at #awaitParked — queued, before it parks —, and task W2 queues
	behind it; the test cancels W1 there. W1 ends cancelled without writing and its exit passes
	the turn on; the holder is unaffected — it still holds, reads the cell and completes —, the
	cell keeps its value until the borrow returns, and then the next waiter, W2, performs: its
	value is the one written."
	control := SharedStorage managedSize: 1 initial: #initial.
	writer := control readWrite.
	log := self newLog.
	flag := self newFlag.
	script := ScheduleScript named: #cancelWaitingWrite.
	script checkpoint: #awaitParked for: 'w1of218' occurrence: 1.
	script checkpoint: #cancelRequested218.
	script order: #cancelRequested218 before: #awaitParked.
	self runSchedule: script during: [
		TaskScope run: [ :scope |
			| holder |
			holder := scope
				fork: [
					ConformanceSharedAccessCase logEntry: #holding in: log.
					ConformanceSharedAccessCase waitForFlag: flag.
					writer at: 1 ]
				under: (BorrowRequest readOnly: control footprint).
			self waitUntil: [ (self entriesOf: log) includes: #holding ].
			first := Task execute: [ ConformanceSuspendedAccessTest awaitWrite: #w1 into: writer named: 'w1of218' ].
			Checkpoint await: #awaitParked.
			second := Task execute: [ ConformanceSuspendedAccessTest awaitWrite: #w2 into: writer named: 'w2of218' ].
			self waitUntil: [ self isProcessNamed: 'w2of218' waitingOn: #access ].
			first cancel.
			Checkpoint reach: #cancelRequested218.
			self assert: first observation awaitOutcome isCancelled.
			self waitUntil: [ self isProcessNamed: 'w2of218' waitingOn: #access ].
			self assert: #initial equals: (writer at: 1).
			flag at: 1 put: 1.
			scope join.
			self assert: #initial equals: holder value ].
		self assert: #w2 equals: second observation value ].
	self assert: #w2 equals: (writer at: 1).
	self assert: { #holding } equals: (self entriesOf: log)
]

{ #category : #tasks }
ConformanceSuspendedAccessTest class >> awaitInATransaction: aReference and: anotherReference log: aLog [
	"F-34.3-446's task: a transaction whose waiting accesses find both storages lent: a read of
	aReference under an exclusive borrow and a write of anotherReference under a read-only one. It
	logs the faults and what it read, its own write included."
	| answers |
	Processor activeProcess name: 'waiter446'.
	answers := Transaction atomic: [
		| var read |
		read := nil.
		{ (ConformanceSharedAccessCase faultOf: [ read := aReference awaitAt: 1 ]).
		  read.
		  (ConformanceSharedAccessCase faultOf: [ anotherReference awaitAt: 1 put: #tentative ]).
		  (anotherReference at: 1) } ].
	answers do: [ :each | ConformanceSharedAccessCase logEntry: each in: aLog ].
	^ #done
]

{ #category : #tests }
ConformanceSuspendedAccessTest >> testAWaitingAccessOfATransactionIsPublishedWithIt [
	<conforms: 'F-34.3-446'>
	| lentAlone lentToRead reader writer log flag script |
	"§34.3 'a waiting access inside a transaction accepted without TransactionEffectError, proceeding
	as a tentative access once the suspending ordinary grant returns, and published only with the
	transaction' (§4.14.2 'Inside a transaction, a waiting access follows the transaction's
	coordination and recovery rules'), order waitingAccessInATransaction: the transaction waits while
	a child holds both borrows. After their return it reads what the exclusive borrower wrote and
	writes the other storage; held at #atomicBeforeCommit, it alone sees that write, and everyone
	sees it after the commit."
	lentAlone := SharedStorage managedSize: 1 initial: #initial.
	lentToRead := SharedStorage managedSize: 1 initial: #initial.
	reader := lentToRead readOnly.
	writer := lentToRead readWrite.
	log := self newLog.
	flag := self newFlag.
	script := ScheduleScript named: #waitingAccessInATransaction.
	script checkpoint: #atomicBeforeCommit for: 'waiter446' occurrence: 1.
	script checkpoint: #looked446.
	script order: #looked446 before: #atomicBeforeCommit.
	self runSchedule: script during: [
		| waiter |
		waiter := TaskScope run: [ :scope |
			| storage waiting |
			storage := lentAlone readWrite.
			scope
				fork: [
					storage at: 1 put: #borrower.
					Checkpoint reach: #lent446.
					ConformanceSharedAccessCase waitForFlag: flag.
					#done ]
				under: (BorrowRequest exclusive: lentAlone footprint).
			scope
				fork: [
					ConformanceSharedAccessCase waitForFlag: flag.
					#done ]
				under: (BorrowRequest readOnly: lentToRead footprint).
			self waitUntil: [ (self arrivalsAt: #lent446) = 1 ].
			waiting := Task execute: [
				ConformanceSuspendedAccessTest awaitInATransaction: storage and: writer log: log ].
			self waitUntil: [ self isProcessNamed: 'waiter446' waitingOn: #access ].
			flag at: 1 put: 1.
			scope join.
			waiting ].
		Checkpoint await: #atomicBeforeCommit.
		self assert: #initial equals: (reader at: 1).
		Checkpoint reach: #looked446.
		self assert: #done equals: waiter observation value ].
	self assert: #(#ok #borrower #ok #tentative) asArray equals: (self entriesOf: log).
	self assert: #tentative equals: (reader at: 1)
]
