"Conformance tests of weak references (spec §28.4: ""Instance enumeration, weak references, and
finalization must not expose provisional or discarded allocations. … Collection timing is not
deterministic, but application-visible observations still require a legal reference
explanation.""; ADR-023 B.2, C.3, C.5, F.1, the owner's decision D47; slice WS-W2.1): the rows
R-28.4-01 to R-28.4-03, hand-selected R- rows of stage 1, over WeakArray, whose slots the
collector's weak policy clears since slice WS-W2.1.

- R-28.4-01: a weak slot never exposes a discarded allocation — after an attempt that stored its
  own allocation into one aborts or retries, the slot answers what it held before the attempt or
  nil, never the discarded object, before and after a collection.
- R-28.4-02: no execution observes a clear its own view cannot explain — an attempt's two reads of
  a weak slot around a collection agree (its owner inside an attempt holds its weak objects
  strongly, C.3 a), and so do a borrower's two reads of lent storage (C.3 b).
- R-28.4-03: weak-slot observations have a legal reference explanation — a slot is cleared only
  when nothing outside it reaches its referent, a store into a weak slot refuses a value (D47), and
  a cleared slot stays nil until a store.

The referents are made by class-side helpers whose frames have returned (C.5: a frame's
temporaries hold their objects), the collections forced with RuntimeDiagnostics collectGarbage;
under the parallel executor and MANYTALK_GC_STRESS collections fall elsewhere too, and every
assertion holds wherever they fall. Children and tasks report through SharedStorage cells and
checkpoint notes, which no rollback touches (ADR-019 Q.5), and run class-side methods, so that no
block sent to a boundary operation captures the test case."
Class {
	#name : #WeakReferencesTest,
	#superclass : #TestCase,
	#category : 'Conformance-Execution'
}

{ #category : #support }
WeakReferencesTest class >> fresh: aNumber [
	"A fresh identity object, told apart by its contents."
	^ OrderedCollection with: aNumber
]

{ #category : #support }
WeakReferencesTest class >> withoutSpeculation: aBlock [
	"aBlock's value with restricted Level 0's candidacy off for its extent (RuntimeDiagnostics
	withoutLevelZeroDo:, a reference execution like any other): under manytalk --level0 a
	speculative attempt's result stays in its owner's attempt table until the owner's next
	candidate send after the issuing frame has returned (ADR-022 D.5), a root like any other, so
	the objects whose clear a test asserts are made where no attempt holds them."
	^ RuntimeDiagnostics withoutLevelZeroDo: aBlock
]

{ #category : #support }
WeakReferencesTest class >> store: aNumber at: index in: aWeakArray [
	"Stores into slot index of aWeakArray a fresh object that nothing else reaches once this frame
	has returned."
	self withoutSpeculation: [ aWeakArray at: index put: (self fresh: aNumber) ]
]

{ #category : #support }
WeakReferencesTest class >> store: aNumber atFirstOf: aWeakArray and: anotherWeakArray [
	"Stores into slot 1 of both arrays one fresh object, which they alone reach once this frame has
	returned."
	self withoutSpeculation: [
		| shared |
		shared := self fresh: aNumber.
		aWeakArray at: 1 put: shared.
		anotherWeakArray at: 1 put: shared ]
]

{ #category : #support }
WeakReferencesTest class >> holderOf: aNumber [
	"A strong Array holding one fresh object, which nothing else reaches once the Array lets go."
	^ self withoutSpeculation: [ Array with: (self fresh: aNumber) ]
]

{ #category : #support }
WeakReferencesTest class >> note: aStringOrSymbol [
	"A mark that survives a rollback: arrive at the checkpoint of that name (ADR-019 Q.5)."
	Checkpoint reach: aStringOrSymbol asSymbol
]

{ #category : #support }
WeakReferencesTest class >> noteSlotsOf: aWeakArray before: anObject [
	"R-28.4-01's notes: whether slot 1 holds anObject, what it held before the attempt, and slot 2
	nil, as it was before the attempt."
	self note: ((aWeakArray at: 1) == anObject ifTrue: [ 'w01first:pre' ] ifFalse: [ 'w01first:other' ]).
	self note: ((aWeakArray at: 2) isNil ifTrue: [ 'w01second:nil' ] ifFalse: [ 'w01second:other' ])
]

{ #category : #tasks }
WeakReferencesTest class >> retriedAttemptPolling: aFlag [
	"R-28.4-01's retried task (ADR-019 D.3): an attempt that reads aFlag notes what the weak slots
	hold before and after a forced collection, stores its own allocations into them and polls
	aFlag; the test's write retries it, and the next attempt, which finds the flag set, notes the
	slots again — the rollback restored them — and commits."
	| pre array |
	pre := self fresh: 1.
	array := WeakArray with: pre with: nil.
	Transaction atomic: [
		aFlag at: 1.
		self noteSlotsOf: array before: pre.
		RuntimeDiagnostics collectGarbage.
		self noteSlotsOf: array before: pre.
		self store: 2 at: 1 in: array.
		self store: 3 at: 2 in: array.
		self note: #w01stored.
		[ (aFlag at: 1) = 0 ] whileTrue: [ Processor yield ] ].
	^ (array at: 1) == pre ifTrue: [ #restored ] ifFalse: [ #committed ]
]

{ #category : #tasks }
WeakReferencesTest class >> readTwice: aWeakArray into: aLog [
	"R-28.4-02's borrower: reads slot 1 of aWeakArray, lent storage, forces a collection, reads it
	again and logs whether each reading found it nil."
	| before after |
	before := (aWeakArray at: 1) isNil.
	RuntimeDiagnostics collectGarbage.
	after := (aWeakArray at: 1) isNil.
	aLog at: 1 put: before.
	aLog at: 2 put: after
]

{ #category : #support }
WeakReferencesTest >> notesBeginningWith: aString [
	"The passed checkpoint names that begin with aString, in pass order, as an Array."
	^ (RuntimeDiagnostics checkpointTrace select: [ :each | each beginsWith: aString ]) asArray
]

{ #category : #support }
WeakReferencesTest >> waitUntil: aBlock [
	"Yield until aBlock answers true; other processes make progress meanwhile."
	1 to: 2000000 do: [ :i |
		aBlock value ifTrue: [ ^ self ].
		Processor yield ].
	self fail: 'the awaited condition never held'
]

{ #category : #tests }
WeakReferencesTest >> testAnAbortedAttemptsAllocationIsNeverExposed [
	<conforms: 'R-28.4-01'>
	"An attempt stores its own allocations into two weak slots — one that held an object before
	the attempt, one that was nil —, keeps them through a forced collection inside the attempt
	(its owner is inside it, C.3 a), and aborts: the slots answer what they held before, the object
	and nil, never the discarded allocations, before and after a collection."
	| pre array outcome |
	pre := WeakReferencesTest fresh: 1.
	array := WeakArray with: pre with: nil.
	outcome := [
		Transaction atomic: [
			WeakReferencesTest store: 2 at: 1 in: array.
			WeakReferencesTest store: 3 at: 2 in: array.
			RuntimeDiagnostics collectGarbage.
			WeakReferencesTest note: ((array at: 1) first = 2 ifTrue: [ 'w01own:kept' ] ifFalse: [ 'w01own:lost' ]).
			Error signal: 'abort the attempt' ] ]
		on: Error
		do: [ :e | e return: #aborted ].
	self assert: outcome equals: #aborted.
	self assert: (self notesBeginningWith: 'w01own:') equals: #(#'w01own:kept').
	self assert: (array at: 1) == pre.
	self assert: (array at: 2) isNil.
	RuntimeDiagnostics collectGarbage.
	self assert: (array at: 1) == pre.
	self assert: (array at: 2) isNil
]

{ #category : #tests }
WeakReferencesTest >> testARetriedAttemptsAllocationIsNeverExposed [
	<conforms: 'R-28.4-01'>
	"A task's attempt reads a shared flag, notes its weak slots before and after a forced
	collection, stores its own allocations into them and polls the flag; the test sets the flag,
	the attempt's next read fails the read-version extension and it retries (ADR-019 D.3). Every
	attempt — the retried one included — notes the slots as they were before the transaction,
	before and after its collection: the object and nil, never the discarded allocations of the
	attempt before it."
	| flag task notes attempts |
	flag := SharedStorage size: 1 initial: 0.
	task := Task execute: [ WeakReferencesTest retriedAttemptPolling: flag ].
	self waitUntil: [ (self notesBeginningWith: 'w01stored') notEmpty ].
	flag at: 1 put: 1.
	self assert: #committed equals: task observation value.
	notes := self notesBeginningWith: 'w01'.
	attempts := notes count: [ :each | each == #w01stored ].
	self assert: attempts >= 2 description: 'the first attempt retried'.
	self assert: (notes count: [ :each | each == #'w01first:pre' ]) equals: 2 * attempts.
	self assert: (notes count: [ :each | each == #'w01second:nil' ]) equals: 2 * attempts.
	self assert: (notes noneSatisfy: [ :each | each endsWith: ':other' ])
]

{ #category : #tests }
WeakReferencesTest >> testAnAttemptsReadsOfAWeakSlotAreExplainedByOneState [
	<conforms: 'R-28.4-02'>
	"Inside a transaction attempt, two reads of a weak slot around a forced collection agree —
	whatever the slot held at the first — and the attempt's own allocation in a weak slot is kept
	(C.3 a: its owner inside the attempt holds its weak objects strongly for the collection, so no
	clear shows the attempt a state no serialization explains, §16.3); outside the attempt the
	slots are private again, and the next collection clears both referents, which nothing else
	reaches."
	| array readings |
	array := WeakArray new: 2.
	WeakReferencesTest store: 1 at: 1 in: array.
	readings := Transaction atomic: [
		| before after own |
		before := (array at: 1) isNil.
		WeakReferencesTest store: 2 at: 2 in: array.
		RuntimeDiagnostics collectGarbage.
		after := (array at: 1) isNil.
		own := (array at: 2) isNil.
		{ before. after. own } ].
	self assert: (readings at: 1) = (readings at: 2) description: 'a clear between two reads of one slot'.
	self deny: (readings at: 3) description: 'the attempt''s own allocation was cleared under it'.
	RuntimeDiagnostics collectGarbage.
	self assert: (array at: 1) isNil.
	self assert: (array at: 2) isNil
]

{ #category : #tests }
WeakReferencesTest >> testABorrowersReadsOfLentStorageAreExplainedByOneState [
	<conforms: 'R-28.4-02'>
	"A child that borrows a region read-only reads a weak slot of it, forces a collection and reads
	it again: the two readings agree (C.3 b: a lent region's weak objects hold strongly while it is
	lent, so a read-only lend stays immutable while it lasts, ADR-020 C.1); once the borrow has
	returned, the next collection clears the referent, which nothing else reaches."
	| region array log |
	region := OwnedRegion create.
	array := region allocateDuring: [ WeakArray new: 1 ].
	WeakReferencesTest store: 1 at: 1 in: array.
	log := SharedStorage size: 2 initial: nil.
	TaskScope run: [ :scope |
		scope
			fork: [ WeakReferencesTest readTwice: array into: log ]
			under: (BorrowRequest readOnly: region control wholeRegionFootprint).
		scope join ].
	self assert: (log at: 1) notNil.
	self assert: (log at: 1) = (log at: 2) description: 'a clear between two reads of lent storage'.
	RuntimeDiagnostics collectGarbage.
	self assert: (array at: 1) isNil
]

{ #category : #tests }
WeakReferencesTest >> testASlotIsClearedOnlyWhenNothingElseReachesItsReferent [
	<conforms: 'R-28.4-03'>
	"A referent the test's temporaries reach, one a strong Array reaches and one a region-0 global
	reaches are kept through collections; one that only weak slots reach — of one array, or of two
	— is cleared from every slot; a referent the strong Array let go is cleared by the next
	collection; a cleared slot stays nil through later collections until a store, which it then
	answers."
	| held holder array other |
	held := WeakReferencesTest fresh: 1.
	holder := WeakReferencesTest holderOf: 2.
	array := WeakArray new: 5.
	other := WeakArray new: 1.
	array at: 1 put: held.
	array at: 2 put: holder first.
	array at: 3 put: Smalltalk.
	WeakReferencesTest store: 4 at: 4 in: array.
	WeakReferencesTest store: 5 atFirstOf: other and: (WeakArray new: 1).
	array at: 5 put: other.
	RuntimeDiagnostics collectGarbage.
	self assert: (array at: 1) == held.
	self assert: (array at: 2) == holder first.
	self assert: (array at: 3) == Smalltalk.
	self assert: (array at: 4) isNil.
	self assert: (array at: 5) == other.
	self assert: (other at: 1) isNil.
	holder at: 1 put: nil.
	RuntimeDiagnostics collectGarbage.
	self assert: (array at: 2) isNil.
	self assert: (array at: 1) == held.
	RuntimeDiagnostics collectGarbage.
	self assert: (array at: 2) isNil.
	self assert: (array at: 4) isNil.
	array at: 4 put: held.
	RuntimeDiagnostics collectGarbage.
	self assert: (array at: 4) == held
]

{ #category : #tests }
WeakReferencesTest >> testAStoreIntoAWeakSlotRefusesAValue [
	<conforms: 'R-28.4-03'>
	"D47: a store into a weak slot refuses a value — an immediate, true, false, a String, a Symbol,
	a completed value, one embedding an identity object — with InvalidArgument before any change,
	at:put:, basicAt:put: and the constructors alike, decided by the value's branch (no value is
	ever a weak referent, so none is ever cleared); nil and every identity object, a read-only one
	included, are stored."
	| held literal array values |
	held := WeakReferencesTest fresh: 1.
	literal := #(1 2).
	array := WeakArray with: held with: nil.
	values := { 3. -7. $a. true. false. 'text'. #symbol. 3 / 4. 2.5. 100000000000000000000. 1 -> 2. #key -> (OrderedCollection new) }.
	values do: [ :value |
		self should: [ array at: 1 put: value ] raise: InvalidArgument.
		self should: [ array basicAt: 2 put: value ] raise: InvalidArgument.
		self should: [ WeakArray with: value ] raise: InvalidArgument.
		self should: [ WeakArray withAll: { held. value } ] raise: InvalidArgument.
		self should: [ WeakIdentitySet new add: value ] raise: InvalidArgument.
		self assert: (array at: 1) == held.
		self assert: (array at: 2) isNil ].
	self assert: (array at: 2 put: literal) == literal.
	self assert: (array basicAt: 2 put: nil) isNil.
	self assert: (array at: 1 put: nil) isNil.
	self assert: (array at: 1) isNil
]
