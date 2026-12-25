"A transaction that waits behind an ordinary grant keeps nothing from anybody (spec §4.16.6, §4.14.2,
§16.5, §16.8.4; ADR-019 F.3, I.3; the §34.3 'Grants and transactions' bullets): a waiting access
inside an attempt gives the attempt up, with its tentative writes and its family's transaction-local
grants, and the transaction waits at its retry point, outside any attempt.

- F-34.3-448, F-34.3-457: a callback holds one storage and waits for another, whose holder, or a
  third process while the holder keeps its grant, writes the first.
- F-34.3-449: a combining invocation holds a storage and awaits an operand whose invocation waits.
- F-34.3-450: a later callback of a disjoint plan holds a storage while an earlier one waits.
- F-34.3-451: the holder of the ordinary grant publishes a transaction of its own meanwhile.
- F-34.3-452: the holder writes a cell that the waiting transaction has written.
- F-34.3-455: a transaction that has nothing to do with the wait publishes meanwhile.

The process that holds the ordinary grant goes on once it sees the transaction parked on its access
(RuntimeDiagnostics processes, wait kind #access); it returns the grant last."
Class {
	#name : #ConformanceWaitingAttemptTest,
	#superclass : #ConformanceTransactionLocalCase,
	#category : 'Conformance-TransactionLocal'
}

{ #category : #roles }
ConformanceWaitingAttemptTest class >> awaitWaitIn: aString [
	"Yield until a process of the transaction aString — its own, 'waiter<aString>', or a callback's,
	'member<aString>' — is parked on a waiting access."
	[ (self isProcessNamed: 'waiter' , aString waitingOn: #access)
		or: [ self isProcessNamed: 'member' , aString waitingOn: #access ] ]
			whileFalse: [ Processor yield ]
]

{ #category : #callbacks }
ConformanceWaitingAttemptTest class >> hold: aReference thenAwait: anotherReference tag: aString [
	"A callback that holds aReference's storage and awaits the first cell of anotherReference."
	self named: 'member' , aString.
	aReference at: 1 put: #member.
	self note: 'memberHolds' , aString.
	^ anotherReference awaitAt: 1
]

{ #category : #callbacks }
ConformanceWaitingAttemptTest class >> hold: aReference tag: aString [
	"A callback that holds aReference's storage, writes it and answers what it found there."
	| found |
	self note: 'laterHolds' , aString.
	found := aReference at: 1.
	aReference at: 1 put: #member.
	^ found
]

{ #category : #callbacks }
ConformanceWaitingAttemptTest class >> await: aReference tag: aString [
	"A callback that awaits the first cell of aReference."
	self named: 'member' , aString.
	self note: 'memberWaits' , aString.
	^ aReference awaitAt: 1
]

{ #category : #borrowers }
ConformanceWaitingAttemptTest class >> holding: aReference write: anotherReference tag: aString log: aLog [
	"The holder of an ordinary grant on aReference's storage: once the transaction waits for it, write
	the first cell of anotherReference, log the outcome and whether the transaction waits still, write
	its own storage and settle, which returns the grant."
	self named: 'holder' , aString.
	self awaitWaitIn: aString.
	self logEntry: (self faultOf: [ anotherReference at: 1 put: #holder ]) in: aLog.
	self note: 'holderWrote' , aString.
	aReference at: 1 put: #given.
	^ #settled
]

{ #category : #borrowers }
ConformanceWaitingAttemptTest class >> holding: aReference until: aSymbol tag: aString [
	"A holder that keeps its grant until the checkpoint aSymbol has been passed."
	self named: 'holder' , aString.
	Checkpoint await: aSymbol.
	aReference at: 1 put: #given.
	^ #settled
]

{ #category : #tasks }
ConformanceWaitingAttemptTest class >> write: aReference whenWaiting: aString log: aLog [
	"A process with no grant: once the transaction waits, write the first cell of aReference and log
	the outcome."
	self awaitWaitIn: aString.
	self logEntry: (self faultOf: [ aReference at: 1 put: #third ]) in: aLog.
	self note: 'thirdWrote' , aString.
	^ #written
]

{ #category : #fixtures }
ConformanceWaitingAttemptTest >> managed: anObject [
	"The control of a fresh storage of one cell holding anObject, managed by the test process."
	^ SharedStorage managedSize: 1 initial: anObject
]

{ #category : #tests }
ConformanceWaitingAttemptTest >> testTheHolderReachesAStorageThatTheWaitingTransactionHeld [
	<conforms: 'F-34.3-448'>
	"§34.3 'a transaction holding a transaction-local grant on one storage and waiting behind an
	ordinary grant on another, the holder of that ordinary grant then accessing the first storage: the
	holder's access proceeding, the holder settling, and the transaction completing afterwards, with
	no application-visible conflict in either execution'."
	| held lent heldCells lentCells plan log answer |
	self class named: 'waiter448'.
	held := self managed: #before.
	lent := self managed: #before.
	heldCells := held readWrite.
	lentCells := lent readWrite.
	plan := BorrowRequest exclusiveEach: { held footprint }.
	log := self newLog.
	answer := TaskScope run: [ :scope | | holder answers |
		holder := scope
			fork: [ ConformanceWaitingAttemptTest holding: lentCells write: heldCells tag: '448' log: log ]
			under: (BorrowRequest exclusive: lent footprint).
		answers := Transaction atomic: [
			#(1)
				parallelCollect: [ :i | ConformanceWaitingAttemptTest hold: heldCells thenAwait: lentCells tag: '448' ]
				under: plan ].
		{ answers first. holder value } ].
	self assert: #(#given #settled) asArray equals: answer.
	self assert: #(#ok) asArray equals: (self entriesOf: log).
	self assert: #member equals: (heldCells at: 1)
]

{ #category : #tests }
ConformanceWaitingAttemptTest >> testAThirdProcessReachesTheStorageWhileTheGrantIsKept [
	<conforms: 'F-34.3-457'>
	"§34.3 'the same arrangement with the ordinary grant kept by a third execution: the external access
	to the first storage proceeding while that grant is still kept'. The holder returns its grant only
	after the write, so the write cannot have waited for that."
	| held lent heldCells lentCells plan log answer |
	self class named: 'waiter457'.
	held := self managed: #before.
	lent := self managed: #before.
	heldCells := held readWrite.
	lentCells := lent readWrite.
	plan := BorrowRequest exclusiveEach: { held footprint }.
	log := self newLog.
	answer := TaskScope run: [ :scope | | third answers |
		scope
			fork: [ ConformanceWaitingAttemptTest holding: lentCells until: #thirdWrote457 tag: '457' ]
			under: (BorrowRequest exclusive: lent footprint).
		third := Task execute: [ ConformanceWaitingAttemptTest write: heldCells whenWaiting: '457' log: log ].
		answers := Transaction atomic: [
			#(1)
				parallelCollect: [ :i | ConformanceWaitingAttemptTest hold: heldCells thenAwait: lentCells tag: '457' ]
				under: plan ].
		{ answers first. third observation value } ].
	self assert: #(#given #written) asArray equals: answer.
	self assert: #(#ok) asArray equals: (self entriesOf: log).
	self assert: #member equals: (heldCells at: 1)
]

{ #category : #tests }
ConformanceWaitingAttemptTest >> testAnInvocationThatAwaitsAnOperandKeepsNoStorage [
	<conforms: 'F-34.3-449'>
	"§34.3 'a reduction inside a transaction in which a combining invocation holds a transaction-local
	grant on one storage from admission and awaits a deferred operand, the invocation that produces the
	operand waits behind an ordinary grant on another storage, and the holder of that ordinary grant
	then accesses the first storage: the holder's access proceeding, the holder settling, and the
	transaction completing afterwards, with no application-visible failure, cancellation, or conflict
	in either execution'. The tree over 0, 1, 2, 3 has three invocations: 0 + 1, 2 + 3 and the root,
	which holds the storage of its own and awaits the second, which awaits the lent one."
	| held lent others heldCells lentCells plan log answer |
	self class named: 'waiter449'.
	held := self managed: #before.
	lent := self managed: 0.
	others := { self managed: 0. self managed: 0 }.
	heldCells := held readWrite.
	lentCells := lent readWrite.
	plan := BorrowRequest exclusiveEach: { (others at: 1) footprint. (others at: 2) footprint. held footprint }.
	log := self newLog.
	answer := TaskScope run: [ :scope | | holder sum |
		holder := scope
			fork: [ ConformanceWaitingAttemptTest holding: lentCells write: heldCells tag: '449' log: log ]
			under: (BorrowRequest exclusive: lent footprint).
		sum := Transaction atomic: [
			#(1 2 3)
				parallelReduceFixed: [ :a :b |
					a = 2 ifTrue: [ ConformanceWaitingAttemptTest await: lentCells tag: '449' ].
					a + b = 6 ifTrue: [ ConformanceWaitingAttemptTest hold: heldCells tag: '449' ].
					a + b ]
				initial: 0
				under: plan ].
		{ sum. holder value } ].
	self assert: #(6 #settled) asArray equals: answer.
	self assert: #(#ok) asArray equals: (self entriesOf: log).
	self assert: #member equals: (heldCells at: 1)
]

{ #category : #tests }
ConformanceWaitingAttemptTest >> testALaterCallbackKeepsNoStorageWhileAnEarlierOneWaits [
	<conforms: 'F-34.3-450'>
	"§34.3 'the same with an all-at-once disjoint plan of a parallel collection: a later child that
	holds an exclusive transaction-local grant, an earlier child that waits behind an ordinary grant,
	and the holder of that grant accessing the later child's footprint and proceeding, whether or not
	the implementation runs the children in their logical order'. The later child finds what the holder
	wrote."
	| first held lent heldCells lentCells plan log answer |
	self class named: 'waiter450'.
	first := self managed: #before.
	held := self managed: #before.
	lent := self managed: #before.
	heldCells := held readWrite.
	lentCells := lent readWrite.
	plan := BorrowRequest exclusiveEach: { first footprint. held footprint }.
	log := self newLog.
	answer := TaskScope run: [ :scope | | holder answers |
		holder := scope
			fork: [ ConformanceWaitingAttemptTest holding: lentCells write: heldCells tag: '450' log: log ]
			under: (BorrowRequest exclusive: lent footprint).
		answers := Transaction atomic: [
			#(1 2)
				parallelCollect: [ :i |
					i = 1
						ifTrue: [ ConformanceWaitingAttemptTest await: lentCells tag: '450' ]
						ifFalse: [ ConformanceWaitingAttemptTest hold: heldCells tag: '450' ] ]
				under: plan ].
		{ answers. holder value } ].
	self assert: { #(#given #holder) asArray. #settled } equals: answer.
	self assert: #(#ok) asArray equals: (self entriesOf: log).
	self assert: #member equals: (heldCells at: 1)
]

{ #category : #tasks }
ConformanceWaitingAttemptTest class >> awaitIn: aReference tag: aString [
	"A transaction, the process 'waiter<aString>', whose only access waits."
	self named: 'waiter' , aString.
	^ Transaction atomic: [ aReference awaitAt: 1 ]
]

{ #category : #borrowers }
ConformanceWaitingAttemptTest class >> holding: aReference publishing: aCell tag: aString log: aLog [
	"F-34.3-451's holder: once the other transaction waits, publish one of its own that reads and
	writes the lent storage and aCell, log that it did and that the other waits still, and settle."
	self named: 'holder' , aString.
	self awaitWaitIn: aString.
	Transaction atomic: [ aReference at: 1 put: #given. aCell at: 1 put: #published ].
	self logEntry: (aCell at: 1) in: aLog.
	self logEntry: (self isProcessNamed: 'waiter' , aString waitingOn: #access) in: aLog.
	^ #settled
]

{ #category : #tests }
ConformanceWaitingAttemptTest >> testTheHolderPublishesWhileAnotherTransactionWaits [
	<conforms: 'F-34.3-451'>
	"§34.3 'a process that holds an ordinary grant on shared storage, a second process that waits for
	that storage in a waiting access inside atomic:, and the first process then executing an atomic: of
	its own before its grant returns: its transaction publishing, the grant returning, and the waiting
	transaction then proceeding and publishing'."
	| lent lentCells cell log answer |
	lent := self managed: #before.
	lentCells := lent readWrite.
	cell := self newCell: nil.
	log := self newLog.
	answer := TaskScope run: [ :scope | | holder waiter |
		holder := scope
			fork: [ ConformanceWaitingAttemptTest holding: lentCells publishing: cell tag: '451' log: log ]
			under: (BorrowRequest exclusive: lent footprint).
		waiter := Task execute: [ ConformanceWaitingAttemptTest awaitIn: lentCells tag: '451' ].
		{ holder value. waiter observation value } ].
	self assert: #(#settled #given) asArray equals: answer.
	self assert: #(#published true) asArray equals: (self entriesOf: log)
]

{ #category : #tasks }
ConformanceWaitingAttemptTest class >> add: anInteger to: aCell thenAwait: aReference tag: aString [
	"F-34.3-452's transaction, the process 'waiter<aString>': add anInteger to aCell, then wait."
	self named: 'waiter' , aString.
	^ Transaction atomic: [
		aCell at: 1 put: (aCell at: 1) + anInteger.
		aReference awaitAt: 1.
		aCell at: 1 ]
]

{ #category : #borrowers }
ConformanceWaitingAttemptTest class >> holding: aReference adding: aCell tag: aString log: aLog [
	"F-34.3-452's holder: write the cell that the waiting transaction has written, outside a
	transaction and inside one, and log after each what the cell holds and whether the wait goes on."
	self named: 'holder' , aString.
	self awaitWaitIn: aString.
	aCell at: 1 put: 1.
	self logEntry: (aCell at: 1) in: aLog.
	self logEntry: (self isProcessNamed: 'waiter' , aString waitingOn: #access) in: aLog.
	Transaction atomic: [ aCell at: 1 put: (aCell at: 1) + 10 ].
	self logEntry: (aCell at: 1) in: aLog.
	self logEntry: (self isProcessNamed: 'waiter' , aString waitingOn: #access) in: aLog.
	^ #settled
]

{ #category : #tests }
ConformanceWaitingAttemptTest >> testTheHolderWritesWhatTheWaitingTransactionWrote [
	<conforms: 'F-34.3-452'>
	"§34.3 'a transaction that has written a shared cell and then waits behind an ordinary grant, the
	holder of that grant writing the same cell outside a transaction and inside one: each write
	proceeding without waiting for the wait to end, and the waiting transaction publishing afterwards
	from a view that includes it'."
	| lent lentCells cell log answer |
	lent := self managed: #before.
	lentCells := lent readWrite.
	cell := self newCell: 0.
	log := self newLog.
	answer := TaskScope run: [ :scope | | holder waiter |
		holder := scope
			fork: [ ConformanceWaitingAttemptTest holding: lentCells adding: cell tag: '452' log: log ]
			under: (BorrowRequest exclusive: lent footprint).
		waiter := Task execute: [ ConformanceWaitingAttemptTest add: 100 to: cell thenAwait: lentCells tag: '452' ].
		{ holder value. waiter observation value } ].
	self assert: #(#settled 111) asArray equals: answer.
	self assert: #(1 true 11 true) asArray equals: (self entriesOf: log).
	self assert: 111 equals: (cell at: 1)
]

{ #category : #tests }
ConformanceWaitingAttemptTest >> testAnUnrelatedTransactionPublishesDuringTheWait [
	<conforms: 'F-34.3-455'>
	"§34.3 'a third transaction that accesses neither the borrowed storage nor a location of the
	waiting transaction beginning and publishing while that transaction waits'. The holder returns its
	grant only after the test process's transaction has published."
	| lent lentCells cell var waiter var published var waits |
	lent := self managed: #before.
	lentCells := lent readWrite.
	cell := self newCell: 0.
	TaskScope run: [ :scope |
		scope
			fork: [ ConformanceWaitingAttemptTest holding: lentCells until: #thirdPublished455 tag: '455' ]
			under: (BorrowRequest exclusive: lent footprint).
		waiter := Task execute: [ ConformanceWaitingAttemptTest awaitIn: lentCells tag: '455' ].
		self class awaitWaitIn: '455'.
		published := Transaction atomic: [ cell at: 1 put: 1. cell at: 1 ].
		waits := self class isProcessNamed: 'waiter455' waitingOn: #access.
		Checkpoint reach: #thirdPublished455 ].
	self assert: 1 equals: published.
	self assert: waits.
	self assert: 1 equals: (cell at: 1).
	self assert: #given equals: waiter observation value
]
