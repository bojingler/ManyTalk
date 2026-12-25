"Transaction recordReads and Transaction readObjects (ADR-T01 F row H14; ADR-019 B.3 and C.12 as
amended; slice tessera-hood-readset): inside a transaction, from recordReads on, the attempt
records the distinct objects whose contents its code reads in the process's own storage — an
Array's slots, a ByteBuffer's bytes, a word object's words (TransactionReadObjectsWords), an
object's instance variables by bytecode and by instVarAt: (TransactionReadObjectsFixture), the
source of a copy —, and readObjects answers them as a fresh Array, each once, in the order of its
first read; never an object only stored into (writtenObjects lists it), one the transaction
allocated, a completed value or read-only literal, shared storage (a SharedStorage cell, a shared
region's object) or an object's shape (size, class, identity); empty outside a transaction. The
tests cover reads before recordReads, its idempotence, the snapshot, atomicNested:'s merge and
discard, a retry and an abort, which drop the record, a collection that moves the objects inside
the attempt, twenty thousand objects, the refusal of transaction-compatible collections and
reductions while recording and of recordReads inside a member, and an actor's objects read in a
turn's transaction (ADR-T01 C.1). They run under both executors and under --level0 and
--level0=broad, where a process outside a transaction may hold broader Level 0's chain record and
records nothing. The primitive's exclusions, the JIT's interpreted fallback and a forced moving
collection are checked once more in Rust (crates/mt-interp/tests/transactions.rs, jit.rs)."
Class {
	#name : #TransactionReadObjectsTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #fixture }
TransactionReadObjectsTest class >> is: anArray exactly: expected [
	"Whether anArray holds exactly the objects of expected, in their order, compared by identity:
	= on Arrays compares contents."
	anArray size = expected size ifFalse: [ ^ false ].
	1 to: expected size do: [ :i | (anArray at: i) == (expected at: i) ifFalse: [ ^ false ] ].
	^ true
]

{ #category : #fixture }
TransactionReadObjectsTest >> is: anArray exactly: expected [
	^ self class is: anArray exactly: expected
]

{ #category : #tests }
TransactionReadObjectsTest >> testOutsideATransactionNothingIsRecorded [
	"No attempt, no record: recordReads answers nil and readObjects an empty Array, fresh each
	time; in the afterCommit: blocks too, which run after the commit."
	| first var later |
	self assert: nil equals: Transaction recordReads.
	first := Transaction readObjects.
	self assert: (first isKindOf: Array).
	self assert: first isEmpty.
	self deny: first == Transaction readObjects.
	Transaction atomic: [
		Transaction recordReads.
		(Array new: 1) at: 1.
		Transaction afterCommit: [
			Transaction recordReads.
			(Array new: 1) at: 1.
			later := Transaction readObjects ] ].
	self assert: later isEmpty
]

{ #category : #tests }
TransactionReadObjectsTest >> testAnObjectReadOftenIsAnsweredOnceAtItsFirstRead [
	"However often an object is read, it is answered once, at its first read."
	| a b c answer |
	a := Array new: 2.
	b := Array new: 2.
	c := Array new: 1.
	answer := Transaction atomic: [
		Transaction recordReads.
		1 to: 3 do: [ :i | b at: 1. a at: 2. b at: 2 ].
		c at: 1.
		a at: 1.
		Transaction readObjects ].
	self assert: (self is: answer exactly: { b. a. c })
]

{ #category : #tests }
TransactionReadObjectsTest >> testIndexedByteWordAndInstanceVariableReadsAreAnswered [
	"An Array's slot, a ByteBuffer's byte, a word object's word, an instance variable read by an
	accessor's bytecode and by instVarAt:, the source of a shallowCopy and of a ByteBuffer's
	replaceFrom:to:with:startingAt: — another buffer or itself — are reads; the destination of
	the copy from another buffer is only written."
	| array buffer words fixture reflected copied destination same answer |
	array := Array new: 3.
	buffer := ByteBuffer new: 4.
	words := TransactionReadObjectsWords new: 2.
	fixture := TransactionReadObjectsFixture new.
	reflected := TransactionReadObjectsFixture new.
	copied := Array new: 2.
	destination := ByteBuffer new: 4.
	same := ByteBuffer new: 4.
	answer := Transaction atomic: [
		Transaction recordReads.
		array at: 3.
		buffer at: 2.
		words basicAt: 1.
		fixture state.
		reflected instVarAt: 2.
		copied shallowCopy.
		destination replaceFrom: 1 to: 2 with: buffer startingAt: 1.
		same replaceFrom: 2 to: 3 with: same startingAt: 1.
		Transaction readObjects ].
	self assert: (self
		is: answer
		exactly: { array. buffer. words. fixture. reflected. copied. same })
]

{ #category : #tests }
TransactionReadObjectsTest >> testAnObjectOnlyStoredIntoIsNotAnswered [
	"A store reads nothing: the object is written (writtenObjects lists it), not read."
	| a b answer |
	a := Array new: 1.
	b := Array new: 1.
	answer := Transaction atomic: [
		Transaction recordReads.
		a at: 1 put: 1.
		b at: 1.
		{ Transaction readObjects. Transaction writtenObjects } ].
	self assert: (self is: (answer at: 1) exactly: { b }).
	self assert: (self is: (answer at: 2) exactly: { a })
]

{ #category : #tests }
TransactionReadObjectsTest >> testAllocationsValuesSharedStorageAndShapesAreNotAnswered [
	"Not answered: an object the transaction allocated, a read-only literal, a completed value, a
	SharedStorage cell, a shared region's object, immediates, and an owned object's size, class
	and identity, which its header gives."
	| storage region shared literal value owned answer |
	storage := SharedStorage size: 1 initial: 0.
	region := SharedRegion create.
	shared := region allocateDuring: [ Array new: 1 ].
	literal := #(1 2 3).
	value := 'a value' , ' completed'.
	owned := Array new: 2.
	answer := Transaction atomic: [ | fresh |
		Transaction recordReads.
		fresh := Array new: 2.
		fresh at: 1 put: 3.
		fresh at: 1.
		literal at: 2.
		value size.
		value = 'another'.
		storage at: 1.
		shared at: 1.
		3 + 4.
		owned size.
		owned class.
		owned == fresh.
		owned identityHash.
		Transaction readObjects ].
	self assert: answer isEmpty
]

{ #category : #tests }
TransactionReadObjectsTest >> testAReadOnlyCopyIsNotAnsweredItsSourceIs [
	"asReadOnlyCopy answers a read-only identity Array (tag 1), immutable storage: reading it
	records nothing, whoever made it; making it reads its source, which is answered."
	| source copy answer |
	source := Array new: 2.
	copy := source asReadOnlyCopy.
	answer := Transaction atomic: [ | inside |
		Transaction recordReads.
		copy at: 1.
		inside := source asReadOnlyCopy.
		inside at: 2.
		Transaction readObjects ].
	self assert: copy isReadOnly.
	self assert: (self is: answer exactly: { source })
]

{ #category : #tests }
TransactionReadObjectsTest >> testReadsBeforeRecordReadsAreNotAnswered [
	"Recording begins with recordReads: an object read only before it is not answered, one read
	before and after it is, at its read after it."
	| before after both answer |
	before := Array new: 1.
	after := Array new: 1.
	both := Array new: 1.
	answer := Transaction atomic: [
		before at: 1.
		both at: 1.
		Transaction recordReads.
		after at: 1.
		both at: 1.
		Transaction readObjects ].
	self assert: (self is: answer exactly: { after. both })
]

{ #category : #tests }
TransactionReadObjectsTest >> testRecordReadsIsIdempotentAndAnswersNil [
	"A second recordReads changes nothing: the record goes on."
	| a b answer |
	a := Array new: 1.
	b := Array new: 1.
	answer := Transaction atomic: [ | first second |
		first := Transaction recordReads.
		a at: 1.
		second := Transaction recordReads.
		b at: 1.
		a at: 1.
		{ first. second. Transaction readObjects } ].
	self assert: nil equals: (answer at: 1).
	self assert: nil equals: (answer at: 2).
	self assert: (self is: (answer at: 3) exactly: { a. b })
]

{ #category : #tests }
TransactionReadObjectsTest >> testTheAnswerIsASnapshot [
	"readObjects answers the record as it is: later reads are in a later answer only."
	| a b answer |
	a := Array new: 1.
	b := Array new: 1.
	answer := Transaction atomic: [ | early |
		Transaction recordReads.
		a at: 1.
		early := Transaction readObjects.
		b at: 1.
		early at: 1.
		{ early. Transaction readObjects } ].
	self assert: (self is: (answer at: 1) exactly: { a }).
	self assert: (self is: (answer at: 2) exactly: { a. b })
]

{ #category : #tests }
TransactionReadObjectsTest >> testAnAtomicNestedBlocksReadsStayAfterItsMergeAndItsDiscard [
	"atomicNested:'s layer is part of the attempt: its reads are recorded, and they stay after its
	end, merged or discarded — what the block read decided what it did."
	| outer merged discarded answer |
	outer := Array new: 1.
	merged := Array new: 1.
	discarded := Array new: 1.
	answer := Transaction atomic: [ | inside after |
		Transaction recordReads.
		outer at: 1.
		inside := Transaction atomicNested: [
			merged at: 1.
			Transaction readObjects ].
		[ Transaction atomicNested: [ discarded at: 1. 1 / 0 ] ]
			on: ZeroDivide do: [ :e | nil ].
		after := Transaction readObjects.
		{ inside. after } ].
	self assert: (self is: (answer at: 1) exactly: { outer. merged }).
	self assert: (self is: (answer at: 2) exactly: { outer. merged. discarded })
]

{ #category : #tests }
TransactionReadObjectsTest >> testRecordingBegunInsideAnAtomicNestedBlockOutlivesIt [
	"recordReads inside an atomicNested: block holds for the rest of the attempt, after the
	block's discard too: no code under the record turns it off."
	| a answer |
	a := Array new: 1.
	answer := Transaction atomic: [
		[ Transaction atomicNested: [ Transaction recordReads. 1 / 0 ] ]
			on: ZeroDivide do: [ :e | nil ].
		a at: 1.
		Transaction readObjects ].
	self assert: (self is: answer exactly: { a })
]

{ #category : #tests }
TransactionReadObjectsTest >> testAnAbortDropsTheRecord [
	"An abort ends the attempt and its record: the next transaction records nothing unless it
	asks."
	| a b answer |
	a := Array new: 1.
	b := Array new: 1.
	self
		should: [ Transaction atomic: [ Transaction recordReads. a at: 1. 1 / 0 ] ]
		raise: ZeroDivide.
	answer := Transaction atomic: [ b at: 1. Transaction readObjects ].
	self assert: answer isEmpty
]

{ #category : #tests }
TransactionReadObjectsTest >> testARetryDropsTheFirstAttemptsReads [
	"§16.5, ADR-019 B.6: a reader's first attempt records, reads one object and a shared counter
	and is held before its commit; the test writes the counter, so the commit fails its
	validation and the attempt retries, reading the other object since the counter changed. The
	answer the committed attempt computed names that object only: the first attempt's reads went
	with its record, and the retried block recorded because it asked again."
	| counter script var answer var holder |
	counter := SharedStorage size: 1 initial: 0.
	script := ScheduleScript named: #readObjectsRetry.
	script checkpoint: #atomicBeforeCommit for: 'reader' occurrence: 1.
	script checkpoint: #conflictWritten.
	script order: #conflictWritten before: #atomicBeforeCommit.
	self runSchedule: script during: [
		holder := [ | first second read |
			Processor activeProcess name: 'reader'.
			first := Array new: 1.
			second := Array new: 1.
			read := Transaction atomic: [
				Transaction recordReads.
				(counter at: 1) = 0
					ifTrue: [ first at: 1 ]
					ifFalse: [ second at: 1 ].
				counter at: 1 put: (counter at: 1) + 1.
				Transaction readObjects ].
			{ TransactionReadObjectsTest is: read exactly: { second } } asReadOnlyCopy ] future.
		Checkpoint await: #atomicBeforeCommit.
		counter at: 1 put: 10.
		Checkpoint reach: #conflictWritten.
		answer := holder value ].
	self assert: { true } equals: answer.
	self assert: 11 equals: (counter at: 1)
]

{ #category : #tests }
TransactionReadObjectsTest >> testFamiliesAreRefusedWhileRecording [
	"While the attempt records, the operations that start family members — whose reads the
	record would not see — are refused with TransactionEffectError before effect:
	parallelCollect:, parallelDo: (collectionRun), parallelReduce:initial: and
	parallelReduceFixed:initial: (reductionRun). Before recordReads, in the same transaction,
	they run."
	| cell answer |
	cell := SharedStorage size: 1 initial: 0.
	answer := Transaction atomic: [ | before refusals |
		before := #(1 2 3) parallelReduce: [ :a :b | a + b ] initial: 0.
		Transaction recordReads.
		refusals := {
			[ #(1 2) parallelCollect: [ :x | cell at: 1 put: x. x ] ]
				on: TransactionEffectError do: [ :e | e return: #refused ].
			[ #(1 2) parallelDo: [ :x | cell at: 1 put: x ] ]
				on: TransactionEffectError do: [ :e | e return: #refused ].
			[ #(1 2 3) parallelReduce: [ :a :b | cell at: 1 put: a. a + b ] initial: 0 ]
				on: TransactionEffectError do: [ :e | e return: #refused ].
			[ #(1 2 3) parallelReduceFixed: [ :a :b | cell at: 1 put: a. a + b ] initial: 0 ]
				on: TransactionEffectError do: [ :e | e return: #refused ] }.
		{ before. refusals } ].
	self assert: 6 equals: (answer at: 1).
	self assert: #(#refused #refused #refused #refused) asArray equals: (answer at: 2).
	self assert: 0 equals: (cell at: 1)
]

{ #category : #tests }
TransactionReadObjectsTest >> testInsideAMemberRecordReadsIsRefused [
	"Inside a member of a transaction-compatible collection recordReads is refused with
	TransactionEffectError: a member's record is handed in to its family, never to its parent's
	owned reads."
	| answer |
	answer := Transaction atomic: [
		#(1 2) parallelCollect: [ :x |
			[ Transaction recordReads. x ]
				on: TransactionEffectError do: [ :e | e return: #refused ] ] ].
	self assert: #(#refused #refused) asArray equals: answer
]

{ #category : #tests }
TransactionReadObjectsTest >> testAnActorTurnsTransactionAnswersTheActorsObjects [
	"Inside a turn's recording transaction the actor-owned objects the turn reads are answered,
	each once — the behaviour first, whose slots name them —, and neither an object it only
	stores into after reading nor one the transaction allocates adds an entry (ADR-T01 C.1: a
	TESSERA turn)."
	| actor |
	actor := (Actor spawn: TransactionReadObjectsFixture) reference.
	self assert: { 3. true } equals: (actor request: #readInATransaction) value.
	self assert: { 3. true } equals: (actor request: #readInATransaction) value
]

{ #category : #tests }
TransactionReadObjectsTest >> testTheRecordOutlivesACollectionThatMovesTheObjects [
	"A collection inside the attempt moves every object: the objects read before it are not
	answered twice when read again after it, and the answer names them where they are now."
	| objects var same answer |
	objects := Array new: 100.
	1 to: 100 do: [ :i | objects at: i put: (Array new: 1) ].
	answer := Transaction atomic: [
		Transaction recordReads.
		objects do: [ :each | each at: 1 ].
		RuntimeDiagnostics collectGarbage.
		objects do: [ :each | each at: 1 ].
		RuntimeDiagnostics collectGarbage.
		Transaction readObjects ].
	self assert: 101 equals: answer size.
	self assert: (answer at: 1) == objects.
	same := true.
	1 to: 100 do: [ :i | (answer at: i + 1) == (objects at: i) ifFalse: [ same := false ] ].
	self assert: same
]

{ #category : #tests }
TransactionReadObjectsTest >> testTwentyThousandDistinctObjectsAreAllAnswered [
	"Twenty thousand distinct objects read, twice the dependency bound of a TESSERA turn (TESSERA
	v1.6 Appendix A), are all answered, each once, in the order of their first reads."
	| objects var same answer |
	objects := Array new: 20000.
	1 to: 20000 do: [ :i | objects at: i put: (Array new: 1) ].
	answer := Transaction atomic: [
		Transaction recordReads.
		objects do: [ :each | each at: 1 ].
		objects do: [ :each | each at: 1 ].
		Transaction readObjects ].
	self assert: 20001 equals: answer size.
	self assert: (answer at: 1) == objects.
	same := true.
	1 to: 20000 do: [ :i | (answer at: i + 1) == (objects at: i) ifFalse: [ same := false ] ].
	self assert: same
]
