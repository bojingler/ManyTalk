"Who waits for the token of a transaction that conflicts keep discarding, and who wakes them (spec
§16.8.2, §27.2; ADR-019's amendment 'A bound on the discards of a transaction'). These tests are the
runtime's own: the specification leaves the way open.

The process named 'first' runs a transaction whose first 16 attempts a neighbour's writes discard.
Attempt 17 has the token. It takes many steps and then waits for a borrow, so it gives the token
back, and the others are owed as many steps. When the borrow returns, the process stands at its
retry point and waits for its next pause, wait kind #precedence. Nobody else spins then, so what is
owed is paid by the steps of the test alone, and it is far more than the few that the test needs for
its next move: that the process waits, and what comes next, does not depend on time."
Class {
	#name : #TransactionPrecedenceWaitTest,
	#superclass : #ConformanceTransactionCase,
	#instVars : [ 'tasks' ],
	#category : 'Conformance-Transactions'
}

{ #category : #waiting }
TransactionPrecedenceWaitTest class >> until: aString waitsOn: aSymbol [
	"Yield until the process named aString waits, and for aSymbol."
	[
		RuntimeDiagnostics processes anySatisfy: [ :row |
			(row at: 2) = aString and: [ (row at: 4) == #waiting and: [ (row at: 5) == aSymbol ] ] ] ]
		whileFalse: [ Processor yield ]
]

{ #category : #waiting }
TransactionPrecedenceWaitTest class >> until: aSymbol passed: aNumber [
	[ (ConformanceProgressTest passesOf: aSymbol) >= aNumber ] whileFalse: [ Processor yield ]
]

{ #category : #tasks }
TransactionPrecedenceWaitTest class >> write: bytes in: attemptSymbol note: changeSymbol after: startSymbol [
	"Once in each of the first 16 attempts, write the neighbour of element 1. Parked until
	startSymbol has been passed."
	Checkpoint await: startSymbol.
	1 to: 16 do: [ :k |
		self until: attemptSymbol passed: k.
		bytes at: 2 put: k.
		self note: changeSymbol ].
	^ #written
]

{ #category : #tasks }
TransactionPrecedenceWaitTest class >> first: bytes awaiting: lent [
	"The transaction of the class comment; lent is the storage it waits for. Answer the number of the
	attempt that was published."
	Processor activeProcess name: 'first'.
	self note: #firstBegins.
	^ Transaction atomic: [ | old k |
		old := bytes at: 1.
		self note: #attemptA.
		k := ConformanceProgressTest passesOf: #attemptA.
		k <= 16
			ifTrue: [ self until: #changedA passed: k ]
			ifFalse: [
				k = 17 ifTrue: [
					ConformanceProgressTest work: 3600.
					self note: #waits ].
				lent awaitAt: 1 ].
		bytes at: 1 put: old + 1.
		k ]
]

{ #category : #tasks }
TransactionPrecedenceWaitTest class >> second: bytes [
	"A transaction that shares nothing with the first one. Its first 16 attempts are discarded too, so
	it asks for the token; nobody disturbs it after that."
	self note: #secondBegins.
	^ Transaction atomic: [ | old k |
		old := bytes at: 1.
		self note: #attemptB.
		k := ConformanceProgressTest passesOf: #attemptB.
		k <= 16 ifTrue: [ self until: #changedB passed: k ].
		bytes at: 1 put: old + 1.
		k ]
]

{ #category : #running }
TransactionPrecedenceWaitTest >> start: aBlock [
	"A task that evaluates aBlock, cancelled at the end of the test. A cancellation of the test waits
	while the task is started and noted (§8.4), so that it leaves none behind."
	| var task |
	[ ] ensure: [
		task := Task execute: aBlock.
		tasks := (tasks ifNil: [ #() ]) copyWith: task ].
	^ task
]

{ #category : #running }
TransactionPrecedenceWaitTest >> tearDown [
	(tasks ifNil: [ #() ]) do: [ :each | each cancel ]
]

{ #category : #fixtures }
TransactionPrecedenceWaitTest >> sharedBytes [
	^ SharedRegion create allocateDuring: [ ByteBuffer new: 8 ]
]

{ #category : #fixtures }
TransactionPrecedenceWaitTest >> lend: aFootprint untilTheFirstWaitsAfter: aSymbol [
	"Lend aFootprint to a child until aSymbol has been passed and the process 'first' waits for it."
	TaskScope run: [ :scope |
		scope
			fork: [
				TransactionPrecedenceWaitTest until: aSymbol passed: 1.
				TransactionPrecedenceWaitTest until: 'first' waitsOn: #access ]
			under: (BorrowRequest exclusive: aFootprint) ]
]

{ #category : #tests }
TransactionPrecedenceWaitTest >> testWhoWaitsForABorrowKeepsNobodyFromTheToken [
	"The storage is lent once more while the first transaction waits for the token, so it waits for
	that borrow instead. The borrower runs a second transaction, which comes to ask for the token too.
	If the first one, the older, kept its place before it, the two would wait for each other for ever."
	| control lent bytesA bytesB first writerA writerB |
	control := SharedStorage managedSize: 1 initial: 0.
	lent := control readWrite.
	bytesA := self sharedBytes.
	bytesB := self sharedBytes.
	first := self start: [
		TransactionPrecedenceWaitTest first: bytesA awaiting: lent ].
	writerA := self start: [
		TransactionPrecedenceWaitTest write: bytesA in: #attemptA note: #changedA after: #firstBegins ].
	writerB := self start: [
		TransactionPrecedenceWaitTest write: bytesB in: #attemptB note: #changedB after: #secondBegins ].
	self lend: control footprint untilTheFirstWaitsAfter: #waits.
	self assert: #written equals: writerA observation value.
	TransactionPrecedenceWaitTest until: 'first' waitsOn: #precedence.
	TaskScope run: [ :scope |
		scope
			fork: [
				TransactionPrecedenceWaitTest until: 'first' waitsOn: #access.
				TransactionPrecedenceWaitTest second: bytesB ]
			under: (BorrowRequest exclusive: control footprint) ].
	self assert: #written equals: writerB observation value.
	self assert: 1 equals: (bytesB at: 1).
	self assert: first observation value > 17.
	self assert: 1 equals: (bytesA at: 1)
]

{ #category : #tests }
TransactionPrecedenceWaitTest >> testACancelledWaitForTheTokenLeavesNothingBehind [
	"The process is cancelled while it waits for the token. The transaction of its cleanup arrives at
	#atomicBeforeCommit, as every commit does that has not waited for the token."
	| control lent bytes own first writer trace cleanup |
	control := SharedStorage managedSize: 1 initial: 0.
	lent := control readWrite.
	bytes := self sharedBytes.
	own := self newFlag.
	first := self start: [
		[ TransactionPrecedenceWaitTest first: bytes awaiting: lent ] ensure: [
			TransactionPrecedenceWaitTest note: #cleans.
			Transaction atomic: [ own at: 1 put: 1 ].
			TransactionPrecedenceWaitTest note: #cleaned ] ].
	writer := self start: [
		TransactionPrecedenceWaitTest write: bytes in: #attemptA note: #changedA after: #firstBegins ].
	self lend: control footprint untilTheFirstWaitsAfter: #waits.
	self assert: #written equals: writer observation value.
	TransactionPrecedenceWaitTest until: 'first' waitsOn: #precedence.
	first cancel.
	self assert: first awaitOutcome isCancelled.
	self assert: 1 equals: (own at: 1).
	trace := RuntimeDiagnostics checkpointTrace.
	cleanup := trace copyFrom: (trace indexOf: #cleans) to: (trace indexOf: #cleaned).
	self assert: (cleanup includes: #atomicBeforeCommit).
	self assert: 0 equals: (bytes at: 1)
]
