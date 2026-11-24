"Transaction writtenObjects (ADR-T01 F row H2, C.1, C.5; the branch's decision T11; slice
tessera-hood-tx-float): inside a transaction, a fresh Array of the distinct objects the running
attempt has written, read from what it keeps for its rollback — the owned objects of its undo log
in the order of their first write, then the shared objects of its redo buffer —, each once
however often it was written; never an older Context (a store into an outer temporary is no
object write), a SharedStorage cell (its storage has no application-visible backing reference,
§4.14.1) or an object the transaction allocated; empty outside a transaction. The tests cover a
process's owned objects, a shared region's object, an actor's objects written in a turn's
transaction (TransactionWrittenObjectsFixture), the layers of atomicNested: and a retry, which
lists only the live attempt's writes. They run under both executors and under --level0 and
--level0=broad, where a process outside a transaction may hold broader Level 0's chain record and
still answers an empty Array. The primitive's ordering and its runtime-protected exclusions are
checked once more in Rust (crates/mt-interp/tests/transactions.rs)."
Class {
	#name : #TransactionWrittenObjectsTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #fixture }
TransactionWrittenObjectsTest class >> is: anArray exactly: expected [
	"Whether anArray holds exactly the objects of expected, in their order, compared by identity:
	= on Arrays compares contents, which writes change."
	anArray size = expected size ifFalse: [ ^ false ].
	1 to: expected size do: [ :i | (anArray at: i) == (expected at: i) ifFalse: [ ^ false ] ].
	^ true
]

{ #category : #fixture }
TransactionWrittenObjectsTest >> is: anArray exactly: expected [
	^ self class is: anArray exactly: expected
]

{ #category : #tests }
TransactionWrittenObjectsTest >> testOutsideATransactionTheAnswerIsEmpty [
	"No attempt, no write: an empty Array, fresh each time; in the afterCommit: blocks too, which
	run after the commit."
	| first var later |
	first := Transaction writtenObjects.
	self assert: (first isKindOf: Array).
	self assert: first isEmpty.
	self deny: first == Transaction writtenObjects.
	Transaction atomic: [
		(Array new: 1) at: 1 put: 0.
		Transaction afterCommit: [ later := Transaction writtenObjects ] ].
	self assert: later isEmpty
]

{ #category : #tests }
TransactionWrittenObjectsTest >> testOwnedObjectsAreListedOnceInTheOrderOfTheirFirstWrite [
	"A process-owned object written twice is listed once, at its first write; an object the
	transaction allocated, and a store into a temporary declared outside, are not listed."
	| a b var t answer |
	a := Array new: 2.
	b := Array new: 2.
	t := 0.
	answer := Transaction atomic: [ | fresh |
		b at: 1 put: 1.
		a at: 1 put: 1.
		a at: 2 put: 2.
		b at: 2 put: 2.
		t := 5.
		fresh := Array new: 1.
		fresh at: 1 put: a.
		Transaction writtenObjects ].
	self assert: (self is: answer exactly: { b. a }).
	self assert: 5 equals: t.
	self assert: 2 equals: (a at: 2)
]

{ #category : #tests }
TransactionWrittenObjectsTest >> testASharedRegionsObjectIsListedAndASharedCellIsNot [
	"A shared region's object, written into the attempt's redo buffer, is listed after the owned
	objects; a SharedStorage cell's write, buffered too, is not: its storage object is the
	runtime's own and has no application-visible backing reference (§4.14.1)."
	| owned shared object storage answer |
	owned := Array new: 1.
	shared := SharedRegion create.
	object := shared allocateDuring: [ Array new: 2 ].
	storage := SharedStorage size: 1 initial: 0.
	answer := Transaction atomic: [
		object at: 1 put: 1.
		storage at: 1 put: 2.
		owned at: 1 put: 3.
		object at: 2 put: 4.
		Transaction writtenObjects ].
	self assert: (self is: answer exactly: { owned. object }).
	self assert: 2 equals: (storage at: 1).
	self assert: 4 equals: (object at: 2)
]

{ #category : #tests }
TransactionWrittenObjectsTest >> testAnActorTurnsTransactionListsTheActorsObjects [
	"Inside a turn's transaction the actor-owned objects the turn writes are listed, each once,
	and an object the transaction allocates is not (ADR-T01 C.1: a TESSERA turn)."
	| actor |
	actor := (Actor spawn: TransactionWrittenObjectsFixture) reference.
	self assert: { 2. true } equals: (actor request: #writeInATransaction) value.
	self assert: { 2. true } equals: (actor request: #writeInATransaction) value
]

{ #category : #tests }
TransactionWrittenObjectsTest >> testInsideAtomicNestedTheEnclosingAndTheLayersWritesAreListed [
	"atomicNested:'s layer is part of the attempt: inside it the enclosing attempt's writes and
	the layer's are listed; a layer's store into an object the enclosing attempt allocated is not;
	after a merge the layer's writes stay, after a discard they are gone with the layer."
	| outer inner discarded answer |
	outer := Array new: 1.
	inner := Array new: 1.
	discarded := Array new: 1.
	answer := Transaction atomic: [ | fresh inside after |
		outer at: 1 put: 1.
		fresh := Array new: 1.
		inside := Transaction atomicNested: [
			inner at: 1 put: 2.
			fresh at: 1 put: 3.
			Transaction writtenObjects ].
		[ Transaction atomicNested: [ discarded at: 1 put: 4. 1 / 0 ] ]
			on: ZeroDivide do: [ :e | nil ].
		after := Transaction writtenObjects.
		{ inside. after } ].
	self assert: (self is: (answer at: 1) exactly: { outer. inner }).
	self assert: (self is: (answer at: 2) exactly: { outer. inner }).
	self assert: nil equals: (discarded at: 1).
	self assert: 2 equals: (inner at: 1)
]

{ #category : #tests }
TransactionWrittenObjectsTest >> testARetryListsOnlyTheLiveAttemptsWrites [
	"§16.5, ADR-019 B.6: a writer's first attempt writes one object, reads a shared counter and is
	held before its commit; the test writes the counter, so the commit fails its validation and
	the attempt retries, writing the other object since the counter changed. The list the
	committed attempt computed names that object only: the first attempt's write was rolled back
	with its record."
	| counter script var answer var holder |
	counter := SharedStorage size: 1 initial: 0.
	script := ScheduleScript named: #writtenObjectsRetry.
	script checkpoint: #atomicBeforeCommit for: 'writer' occurrence: 1.
	script checkpoint: #conflictWritten.
	script order: #conflictWritten before: #atomicBeforeCommit.
	self runSchedule: script during: [
		holder := [ | first second written |
			Processor activeProcess name: 'writer'.
			first := Array new: 1.
			second := Array new: 1.
			written := Transaction atomic: [
				(counter at: 1) = 0
					ifTrue: [ first at: 1 put: #first ]
					ifFalse: [ second at: 1 put: #second ].
				counter at: 1 put: (counter at: 1) + 1.
				Transaction writtenObjects ].
			{ TransactionWrittenObjectsTest is: written exactly: { second }.
				first at: 1.
				second at: 1 } asReadOnlyCopy ] future.
		Checkpoint await: #atomicBeforeCommit.
		counter at: 1 put: 10.
		Checkpoint reach: #conflictWritten.
		answer := holder value ].
	self assert: { true. nil. #second } equals: answer.
	self assert: 11 equals: (counter at: 1)
]
