"Conformance tests of weak references (spec §28.4: ""Instance enumeration, weak references, and
finalization must not expose provisional or discarded allocations. … Collection timing is not
deterministic, but application-visible observations still require a legal reference
explanation.""; ADR-023 B.2, C.3, C.5, D.1, F.1, the owner's decision D47; slices WS-W2.1 and
WS-W2.2): the rows R-28.4-01 to R-28.4-04, hand-selected R- rows of stage 1, over WeakArray, whose
slots the collector's weak policy clears since slice WS-W2.1, and Ephemeron, which the
collector's fixpoint clears since slice WS-W2.2.

- R-28.4-01: a weak slot never exposes a discarded allocation — after an attempt that stored its
  own allocation into one aborts or retries, the slot answers what it held before the attempt or
  nil, never the discarded object, before and after a collection.
- R-28.4-02: no execution observes a clear its own view cannot explain — an attempt's two reads of
  a weak slot around a collection agree (its owner inside an attempt holds its weak objects
  strongly, C.3 a), and so do a borrower's two reads of lent storage (C.3 b).
- R-28.4-03: weak-slot observations have a legal reference explanation — a slot is cleared only
  when nothing outside it reaches its referent, a store into a weak slot refuses a value (D47), and
  a cleared slot stays nil until a store.
- R-28.4-04: ephemerons have a legal reference explanation and expose no discarded allocation —
  an ephemeron's value part is kept while its key is reached from elsewhere and cleared with it, a
  value part that reaches its own key not keeping it; a store into an ephemeron's key refuses a
  value (D47); after an attempt that stored its own allocations into one aborts or retries, it
  holds what it held before the attempt, never the discarded objects.
- F-34.3-294: a transaction makes a weak array and reads it; what it stored is held afterwards.
- F-34.3-810: once a collection has cleared an object's weak references, no weak structure yields it
  again.

And rows of §34.3, stage 1, of the Foundation's 0.10.0:

- F-34.3-277, with R-28.4-03: what a variable still to be read designates is not cleared.
- F-34.3-329: what only a tentative write has made unreachable is not cleared, inside the transaction
  or after its abort.
- F-34.3-334: a referent that a live transaction has read stays through a collection, and its field
  holds it once it has published.
- F-34.3-289: a referent that a read yielded into a temporary is cleared once that is rebound.
- F-34.3-331: a field that a transaction publishes with what it read from a weak slot agrees with
  the slot, wherever collections fall, one while the transaction is held before its commit
  included (order collectionBeforeTheCommit).
- F-34.3-335: a referent that a transaction read and did not deliver is cleared afterwards.
- F-34.3-328: a shared object that only a safe callable's template or an answer plan's argument
  reaches is kept with the callable or the plan, and cleared after it.
- F-34.3-900, with R-28.4-03, and F-34.3-901: a weak reference to a value and one to a stand-in of a
  remote object are refused.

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
	self assert: (self notesBeginningWith: 'w01own:') equals: #(#'w01own:kept') asArray.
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
	<conforms: 'F-34.3-276'>
	<conforms: 'F-34.3-277'>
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
	<conforms: 'F-34.3-900'>
	"D47: a store into a weak slot refuses a value — an immediate, true, false, a String, a Symbol,
	a completed value, one embedding an identity object — with InvalidArgument before any change,
	at:put:, basicAt:put: and the constructors alike, decided by the value's branch (no value is
	ever a weak referent, so none is ever cleared); nil and every identity object, a read-only one
	included, are stored."
	| held readOnly array values |
	held := WeakReferencesTest fresh: 1.
	readOnly := { 1. 2 } asReadOnlyCopy.
	array := WeakArray with: held with: nil.
	values := { 3. -7. $a. true. false. 'text'. #symbol. 3 / 4. 2.5. 100000000000000000000. 1 -> 2. #(1 2). #key -> (OrderedCollection new) }.
	values do: [ :value |
		self should: [ array at: 1 put: value ] raise: InvalidArgument.
		self should: [ array basicAt: 2 put: value ] raise: InvalidArgument.
		self should: [ WeakArray with: value ] raise: InvalidArgument.
		self should: [ WeakArray withAll: { held. value } ] raise: InvalidArgument.
		self should: [ WeakIdentitySet new add: value ] raise: InvalidArgument.
		self assert: (array at: 1) == held.
		self assert: (array at: 2) isNil ].
	self assert: (array at: 2 put: readOnly) == readOnly.
	self assert: (array basicAt: 2 put: nil) isNil.
	self assert: (array at: 1 put: nil) isNil.
	self assert: (array at: 1) isNil
]

{ #category : #support }
WeakReferencesTest class >> ephemeronsOn: aHolder [
	"R-28.4-04's three ephemerons, made with candidacy off: one on the object slot 1 of aHolder
	holds, its value part referring back to its key and holding a fresh object; one on a fresh
	object only its own value part reaches; one on the first's fresh object, which only the
	first's value part reaches."
	^ self withoutSpeculation: [
		| own inner |
		own := self fresh: 2.
		inner := self fresh: 3.
		{
			Ephemeron key: (aHolder at: 1) value: (Array with: (aHolder at: 1) with: inner).
			Ephemeron key: own value: (Array with: own).
			Ephemeron key: inner value: (Array with: inner) } ]
]

{ #category : #support }
WeakReferencesTest class >> storeOwnInto: anEphemeron and: aHolder [
	"R-28.4-04's attempt: its own allocations — fresh objects that only it reaches once this frame
	has returned — become anEphemeron's key, by instVarAt: 1 put:, and its value part, and an
	Ephemeron of its own goes into slot 1 of aHolder; with candidacy off."
	self withoutSpeculation: [
		| own |
		own := self fresh: 2.
		anEphemeron instVarAt: 1 put: own.
		anEphemeron value: (self fresh: 3).
		aHolder at: 1 put: (Ephemeron key: own value: (self fresh: 4)) ]
]

{ #category : #support }
WeakReferencesTest class >> noteEphemeron: anEphemeron before: aKey and: aValue [
	"R-28.4-04's notes: whether anEphemeron holds the key and the value part it held before the
	attempt."
	self note: (anEphemeron key == aKey ifTrue: [ 'w04key:pre' ] ifFalse: [ 'w04key:other' ]).
	self note: (anEphemeron value == aValue ifTrue: [ 'w04value:pre' ] ifFalse: [ 'w04value:other' ])
]

{ #category : #tasks }
WeakReferencesTest class >> retriedEphemeronAttemptPolling: aFlag [
	"R-28.4-04's retried task (ADR-019 D.3): an attempt that reads aFlag notes what an ephemeron
	holds before and after a forced collection, stores its own allocations into the ephemeron's key
	and value part and polls aFlag; the test's write retries it, and the next attempt, which finds
	the flag set, notes the ephemeron again — the rollback restored it — and commits."
	| key previous ephemeron holder |
	key := self fresh: 1.
	previous := self fresh: 0.
	ephemeron := Ephemeron key: key value: previous.
	holder := Array new: 1.
	Transaction atomic: [
		aFlag at: 1.
		self noteEphemeron: ephemeron before: key and: previous.
		RuntimeDiagnostics collectGarbage.
		self noteEphemeron: ephemeron before: key and: previous.
		self storeOwnInto: ephemeron and: holder.
		self note: #w04stored.
		[ (aFlag at: 1) = 0 ] whileTrue: [ Processor yield ] ].
	^ ephemeron key == key ifTrue: [ #restored ] ifFalse: [ #committed ]
]

{ #category : #tests }
WeakReferencesTest >> testAnEphemeronsValuePartLivesExactlyAsLongAsItsKey [
	<conforms: 'R-28.4-04'>
	"An ephemeron keeps its key and its value part while its key is reached from somewhere other
	than ephemerons' value parts — the test's holder, or a surviving ephemeron's value part — and
	loses both together once nothing else reaches the key, a value part that refers back to its own
	key keeping nothing (ADR-023 D.1); a cleared ephemeron stays cleared through later collections."
	| holder ephemerons |
	holder := Array with: (WeakReferencesTest fresh: 1).
	ephemerons := WeakReferencesTest ephemeronsOn: holder.
	RuntimeDiagnostics collectGarbage.
	self deny: (ephemerons at: 1) isCleared.
	self assert: (ephemerons at: 1) key == (holder at: 1).
	self assert: ((ephemerons at: 1) value at: 1) == (holder at: 1).
	self assert: (ephemerons at: 2) isCleared.
	self assert: (ephemerons at: 2) value isNil.
	self deny: (ephemerons at: 3) isCleared.
	self assert: (ephemerons at: 3) key == ((ephemerons at: 1) value at: 2).
	holder at: 1 put: nil.
	RuntimeDiagnostics collectGarbage.
	self assert: (ephemerons allSatisfy: [ :each | each isCleared and: [ each value isNil ] ]).
	RuntimeDiagnostics collectGarbage.
	self assert: (ephemerons allSatisfy: [ :each | each isCleared ])
]

{ #category : #tests }
WeakReferencesTest >> testAStoreIntoAnEphemeronsKeyRefusesAValue [
	<conforms: 'R-28.4-04'>
	"D47: an ephemeron's key is never a value — Ephemeron key:value:, instVarAt: 1 put: and
	WeakIdentityKeyDictionary >> at:put: refuse every value as the key with InvalidArgument before
	any change, decided by the value's branch, so no value is ever a key and none is ever cleared
	—, while the value part takes any object; nil and identity objects, a read-only one included,
	are stored as the key."
	| key readOnly ephemeron values |
	key := WeakReferencesTest fresh: 1.
	readOnly := { 1. 2 } asReadOnlyCopy.
	ephemeron := Ephemeron key: key value: nil.
	values := { 3. -7. $a. true. false. 'text'. #symbol. 3 / 4. 2.5. 100000000000000000000. 1 -> 2. #(1 2). #key -> (OrderedCollection new) }.
	values do: [ :value |
		self should: [ Ephemeron key: value value: 1 ] raise: InvalidArgument.
		self should: [ ephemeron instVarAt: 1 put: value ] raise: InvalidArgument.
		self should: [ WeakIdentityKeyDictionary new at: value put: 1 ] raise: InvalidArgument.
		self assert: ephemeron key == key.
		self assert: (ephemeron value: value) == value.
		self assert: ephemeron value == value ].
	self assert: (ephemeron instVarAt: 1 put: readOnly) == readOnly.
	self assert: (ephemeron instVarAt: 1 put: key) == key.
	self deny: ephemeron isCleared
]

{ #category : #tests }
WeakReferencesTest >> testAWeakReferenceRefusesAStandIn [
	<conforms: 'F-34.3-901'>
	"§28.4: a stand-in of a remote object has no lifetime of its own, since another one of the same object is ==
	to it. So each weak structure refuses it before effect, as it refuses a value. RemoteStandInTest has more."
	| standIn array set dictionary |
	standIn := RemoteStandIn for: RemoteStandInUnroutedFixture oid: (ByteArray new: 16) timeline: 1.
	array := WeakArray new: 1.
	set := WeakIdentitySet new.
	dictionary := WeakIdentityKeyDictionary new.
	self should: [ WeakArray with: standIn ] raise: InvalidArgument.
	self should: [ array at: 1 put: standIn ] raise: InvalidArgument.
	self should: [ set add: standIn ] raise: InvalidArgument.
	self should: [ dictionary at: standIn put: 1 ] raise: InvalidArgument.
	self should: [ Ephemeron key: standIn value: 1 ] raise: InvalidArgument.
	self assert: (array at: 1) isNil.
	self assert: set isEmpty.
	self assert: dictionary isEmpty
]

{ #category : #tests }
WeakReferencesTest >> testAnAbortedAttemptsAllocationIsNeverExposedThroughAnEphemeron [
	<conforms: 'R-28.4-04'>
	"An attempt stores its own allocations into an ephemeron made before it — as its key and as its
	value part — and an ephemeron of its own into a holder, keeps them through a forced collection
	inside the attempt (its owner is inside it, C.3 a), and aborts: the ephemeron answers the key
	and the value part it held before, and the holder nil, never the discarded allocations, before
	and after a collection."
	| key previous ephemeron holder outcome |
	key := WeakReferencesTest fresh: 1.
	previous := WeakReferencesTest fresh: 0.
	ephemeron := Ephemeron key: key value: previous.
	holder := Array new: 1.
	outcome := [
		Transaction atomic: [
			WeakReferencesTest storeOwnInto: ephemeron and: holder.
			RuntimeDiagnostics collectGarbage.
			WeakReferencesTest note: (ephemeron key first = 2 ifTrue: [ 'w04own:kept' ] ifFalse: [ 'w04own:lost' ]).
			Error signal: 'abort the attempt' ] ]
		on: Error
		do: [ :e | e return: #aborted ].
	self assert: outcome equals: #aborted.
	self assert: (self notesBeginningWith: 'w04own:') equals: #(#'w04own:kept') asArray.
	self assert: ephemeron key == key.
	self assert: ephemeron value == previous.
	self assert: (holder at: 1) isNil.
	RuntimeDiagnostics collectGarbage.
	self assert: ephemeron key == key.
	self assert: ephemeron value == previous.
	self assert: (holder at: 1) isNil
]

{ #category : #tests }
WeakReferencesTest >> testARetriedAttemptsAllocationIsNeverExposedThroughAnEphemeron [
	<conforms: 'R-28.4-04'>
	"A task's attempt reads a shared flag, notes an ephemeron's key and value part before and after
	a forced collection, stores its own allocations into them and polls the flag; the test sets the
	flag, the attempt's next read fails the read-version extension and it retries (ADR-019 D.3).
	Every attempt — the retried one included — notes the ephemeron as it was before the
	transaction, before and after its collection: never the discarded allocations of the attempt
	before it."
	| flag task notes attempts |
	flag := SharedStorage size: 1 initial: 0.
	task := Task execute: [ WeakReferencesTest retriedEphemeronAttemptPolling: flag ].
	self waitUntil: [ (self notesBeginningWith: 'w04stored') notEmpty ].
	flag at: 1 put: 1.
	self assert: #committed equals: task observation value.
	notes := self notesBeginningWith: 'w04'.
	attempts := notes count: [ :each | each == #w04stored ].
	self assert: attempts >= 2 description: 'the first attempt retried'.
	self assert: (notes count: [ :each | each == #'w04key:pre' ]) equals: 2 * attempts.
	self assert: (notes count: [ :each | each == #'w04value:pre' ]) equals: 2 * attempts.
	self assert: (notes noneSatisfy: [ :each | each endsWith: ':other' ])
]

{ #category : #support }
WeakReferencesTest class >> storeShared: aNumber of: aSharedRegion at: index in: aWeakArray [
	"Stores into slot index of aWeakArray a fresh object of aSharedRegion that nothing else reaches
	once this frame has returned."
	self withoutSpeculation: [ aWeakArray at: index put: (aSharedRegion allocateDuring: [ self fresh: aNumber ]) ]
]

{ #category : #support }
WeakReferencesTest class >> callableOver: aSharedRegion weaklyIn: aWeakArray [
	"A safe callable whose capture template alone reaches the fresh object of aSharedRegion that slot
	1 of aWeakArray holds."
	^ self withoutSpeculation: [
		| held |
		held := aSharedRegion allocateDuring: [ self fresh: 7 ].
		aWeakArray at: 1 put: held.
		[ held first ] asSafeCallable ]
]

{ #category : #support }
WeakReferencesTest class >> planOver: aSharedRegion weaklyIn: aWeakArray [
	"An answer plan whose argument alone reaches the fresh object of aSharedRegion that slot 2 of
	aWeakArray holds."
	^ self withoutSpeculation: [
		| held |
		held := aSharedRegion allocateDuring: [ self fresh: 8 ].
		aWeakArray at: 2 put: held.
		AnswerPlan on: ZeroDivide choose: #use with: { 1 -> held } ]
]

{ #category : #support }
WeakReferencesTest class >> publish: aWeakArray in: aField and: anArray collecting: aSymbol [
	"F-34.3-331's transaction: it reads both slots of aWeakArray and stores what it read into slot 1 of
	the SharedStorage aField and of anArray, its owner's, with a forced collection where aSymbol
	says."
	self withoutSpeculation: [
		Transaction atomic: [
			| shared own |
			aSymbol == #before ifTrue: [ RuntimeDiagnostics collectGarbage ].
			shared := aWeakArray at: 1.
			own := aWeakArray at: 2.
			aSymbol == #between ifTrue: [ RuntimeDiagnostics collectGarbage ].
			aField at: 1 put: shared.
			anArray at: 1 put: own.
			aSymbol == #after ifTrue: [ RuntimeDiagnostics collectGarbage ] ] ]
]

{ #category : #tasks }
WeakReferencesTest class >> publishIn: aRole region: aSharedRegion field: aField [
	"F-34.3-331's task for a collection by another process: a weak array of its own, published by one
	transaction. Answers whether the field and the slot agree, before and after a last collection,
	each with the owned pair."
	| array holder answers |
	Processor activeProcess name: aRole.
	array := WeakArray new: 2.
	holder := Array new: 1.
	self storeShared: 1 of: aSharedRegion at: 1 in: array.
	self store: 2 at: 2 in: array.
	self publish: array in: aField and: holder collecting: #never.
	answers := OrderedCollection new.
	answers add: (aField at: 1) == (array at: 1); add: (holder at: 1) == (array at: 2).
	RuntimeDiagnostics collectGarbage.
	answers add: (aField at: 1) == (array at: 1); add: (holder at: 1) == (array at: 2).
	^ answers allSatisfy: [ :each | each ]
]

{ #category : #support }
WeakReferencesTest class >> readWithoutDelivering: aWeakArray writing: aField ending: aSymbol [
	"F-34.3-335's attempt: it reads slot 1 of aWeakArray, keeps what it read through a forced
	collection, notes that, and ends without delivering it: by publishing a write of aField, or by
	an abort. A collection between the store and the attempt clears the slot; then there is nothing
	to read, and it notes nothing."
	self withoutSpeculation: [
		[ Transaction atomic: [
			| read |
			read := aWeakArray at: 1.
			RuntimeDiagnostics collectGarbage.
			read isNil ifFalse: [
				self note: ((aWeakArray at: 1) == read ifTrue: [ 'w35:kept' ] ifFalse: [ 'w35:lost' ]) ].
			aField at: 1 put: aSymbol.
			aSymbol == #abort ifTrue: [ Error signal: 'abort the attempt' ] ] ]
			on: Error
			do: [ :e | e return: nil ] ]
]

{ #category : #tests }
WeakReferencesTest >> testAYieldedReferentIsClearedOnceItsTemporaryIsRebound [
	<conforms: 'F-34.3-289'>
	| array var temporary seen |
	"§34.3 'a referent that a weak-reference read yielded into a temporary which has since been
	rebound, and that nothing else reaches: a collection forced afterwards clearing the weak
	reference, its observable counterpart permitting the weak reference to stay uncleared' (§4.12.4
	'That it was yielded keeps nothing reachable'): while the temporary holds the referent a forced
	collection keeps it. In the counterpart nothing forces one, and the slot answers the referent or
	nil. A collection between the store and the read may clear the slot, so the test stores again until
	the read has yielded something."
	array := WeakArray new: 2.
	[ WeakReferencesTest store: 1 at: 1 in: array.
	temporary := array at: 1.
	temporary isNil ] whileTrue.
	RuntimeDiagnostics collectGarbage.
	self assert: temporary first equals: 1.
	self assert: (array at: 1) == temporary.
	temporary := nil.
	RuntimeDiagnostics collectGarbage.
	self assert: (array at: 1) isNil.
	WeakReferencesTest store: 2 at: 2 in: array.
	temporary := array at: 2.
	temporary := nil.
	seen := array at: 2.
	self assert: (seen isNil or: [ seen first = 2 ])
]

{ #category : #tests }
WeakReferencesTest >> testACallableAndAPlanHoldWhatTheyCarry [
	<conforms: 'F-34.3-328'>
	| array var callable var plan |
	"§34.3 'an object of a shared region that is reachable only through the capture template of a
	reachable safe callable, or only through the argument values of a reachable answer plan: a weak
	reference to it not being cleared by a forced collection, and reading as cleared after a collection
	forced once the callable or the plan is unreachable' (§4.12.4, §6.9, §19.12.6)."
	array := WeakArray new: 2.
	callable := WeakReferencesTest callableOver: SharedRegion create weaklyIn: array.
	plan := WeakReferencesTest planOver: SharedRegion create weaklyIn: array.
	RuntimeDiagnostics collectGarbage.
	self assert: 7 equals: callable value.
	self assert: 8 equals: ((array at: 2) at: 1).
	self assert: plan entries size > 0.
	callable := nil.
	RuntimeDiagnostics collectGarbage.
	self assert: (array at: 1) isNil.
	self assert: (array at: 2) notNil.
	plan := nil.
	RuntimeDiagnostics collectGarbage.
	self assert: (array at: 2) isNil
]

{ #category : #tests }
WeakReferencesTest >> testAPublishedReferentAgreesWithItsWeakSlot [
	<conforms: 'F-34.3-331'>
	| region |
	"§34.3 'a transaction that reads a weak reference to an allocation that nothing else reaches and
	stores what it read in a field that it publishes, whatever collections occur: the field
	afterwards holding the allocation, with the weak reference still answering it, or holding what a
	cleared weak reference answers; never the allocation beside a weak reference that reads as
	cleared' (§28.4): a shared field with a shared object and an owned one with an owned object, a
	collection before the transaction, at three points in it, or nowhere, and one afterwards."
	region := SharedRegion create.
	#(#earlier #before #between #after #never) do: [ :point |
		| array field holder |
		array := WeakArray new: 2.
		field := SharedStorage size: 1 initial: #unwritten.
		holder := Array with: #unwritten.
		WeakReferencesTest storeShared: 1 of: region at: 1 in: array.
		WeakReferencesTest store: 2 at: 2 in: array.
		point == #earlier ifTrue: [ RuntimeDiagnostics collectGarbage ].
		WeakReferencesTest publish: array in: field and: holder collecting: point.
		self assert: (field at: 1) == (array at: 1).
		self assert: (holder at: 1) == (array at: 2).
		point == #earlier ifTrue: [
			self assert: (field at: 1) isNil.
			self assert: (holder at: 1) isNil ].
		RuntimeDiagnostics collectGarbage.
		self assert: (array at: 1) == (field at: 1).
		self assert: (array at: 2) == (holder at: 1) ]
]

{ #category : #tests }
WeakReferencesTest >> testAPublishedReferentAgreesAfterACollectionBeforeTheCommit [
	<conforms: 'F-34.3-331'>
	| region field script |
	"F-34.3-331, order collectionBeforeTheCommit: the transaction has read its weak slots and written
	the fields when the test forces a collection, and only then commits."
	region := SharedRegion create.
	field := SharedStorage size: 1 initial: #unwritten.
	script := ScheduleScript named: #collectionBeforeTheCommit.
	script checkpoint: #atomicBeforeCommit for: 'publisher331' occurrence: 1.
	script checkpoint: #collected331.
	script order: #collected331 before: #atomicBeforeCommit.
	self runSchedule: script during: [
		| task |
		task := Task execute: [ WeakReferencesTest publishIn: 'publisher331' region: region field: field ].
		Checkpoint await: #atomicBeforeCommit.
		RuntimeDiagnostics collectGarbage.
		self assert: #unwritten equals: (field at: 1).
		Checkpoint reach: #collected331.
		self assert: task observation value ].
	self deny: (field at: 1) == #unwritten
]

{ #category : #tests }
WeakReferencesTest >> testAReferentNoTransactionDeliveredIsCleared [
	<conforms: 'F-34.3-335'>
	"§34.3 'the same attempt' — 'whose weak-reference read yielded a referent that nothing else
	reaches, with a collection forced while the attempt is live' — 'ending without delivering the
	referent, by a publication or by an abort: a collection forced afterwards clearing the weak
	reference, and a later transaction reading it as cleared' (§28.4; ADR-023 C.3 a)."
	#(#publication #abort) doWithIndex: [ :ending :round |
		| array field var tries |
		array := WeakArray new: 1.
		field := SharedStorage size: 1 initial: #unwritten.
		tries := 0.
		[ (self notesBeginningWith: 'w35:') size < round and: [ tries < 100 ] ] whileTrue: [
			tries := tries + 1.
			WeakReferencesTest store: 1 at: 1 in: array.
			WeakReferencesTest readWithoutDelivering: array writing: field ending: ending ].
		self assert: (ending == #abort ifTrue: [ #unwritten ] ifFalse: [ #publication ]) equals: (field at: 1).
		RuntimeDiagnostics collectGarbage.
		self assert: (Transaction atomic: [ (array at: 1) isNil ]) ].
	self assert: #(#'w35:kept' #'w35:kept') asArray equals: (self notesBeginningWith: 'w35:')
]

{ #category : #support }
WeakReferencesTest class >> weakArrayMadeInATransactionOver: aHolder [
	"F-34.3-294's transaction: it makes a weak array over a fresh object and over the one that slot 1
	of aHolder holds, and stores what it reads from both into slots 2 and 3 of aHolder. Its answer is
	the weak array."
	^ self withoutSpeculation: [
		Transaction atomic: [
			| array |
			array := WeakArray new: 2.
			array at: 1 put: (self fresh: 1).
			array at: 2 put: (aHolder at: 1).
			aHolder at: 2 put: (array at: 1).
			aHolder at: 3 put: (array at: 2).
			aHolder at: 1 put: nil.
			array ] ]
]

{ #category : #tests }
WeakReferencesTest >> testAWeakReferenceIsMadeAndReadInATransaction [
	<conforms: 'F-34.3-294'>
	| holder array |
	"§34.3 'creation and reading of a weak reference inside a transaction being accepted without
	TransactionEffectError, a referent that a read yields being held after the transaction publishes'
	(§16.6, §28.4): the transaction makes the weak array and stores what it reads into fields that it
	publishes. A collection afterwards finds both referents held by them, and once the fields let go
	another clears the slots."
	holder := Array new: 3.
	holder at: 1 put: (WeakReferencesTest fresh: 2).
	array := WeakReferencesTest weakArrayMadeInATransactionOver: holder.
	RuntimeDiagnostics collectGarbage.
	self assert: 1 equals: (holder at: 2) first.
	self assert: 2 equals: (holder at: 3) first.
	self assert: (array at: 1) == (holder at: 2).
	self assert: (array at: 2) == (holder at: 3).
	holder at: 2 put: nil; at: 3 put: nil.
	RuntimeDiagnostics collectGarbage.
	self assert: (array at: 1) isNil.
	self assert: (array at: 2) isNil
]

{ #category : #support }
WeakReferencesTest class >> store: aNumber into: anArray and: aSet and: aDictionary [
	"One fresh object into slots 1 and 2 of the WeakArray anArray, into the WeakIdentitySet aSet and as
	a key into the WeakIdentityKeyDictionary aDictionary; nothing else reaches it once this frame has
	returned. Its identity hash."
	^ self withoutSpeculation: [
		| referent |
		referent := self fresh: aNumber.
		anArray at: 1 put: referent; at: 2 put: referent.
		aSet add: referent.
		aDictionary at: referent put: aNumber.
		referent identityHash ]
]

{ #category : #tests }
WeakReferencesTest >> testAClearedReferentIsYieldedByNoLaterRead [
	<conforms: 'F-34.3-810'>
	| array set dictionary yielded |
	"§34.3 'an allocation whose weak references a collection has cleared being yielded by no later
	weak-reference read or instance enumeration' (§28.4, §4.12.4; there is no instance enumeration):
	four weak references to one object, in two slots, a set and a dictionary. The collection that
	clears one has cleared all, and none yields the object later: not directly, not inside a
	transaction, not after another collection and not once fresh objects have been made."
	array := WeakArray new: 2.
	set := WeakIdentitySet new.
	dictionary := WeakIdentityKeyDictionary new.
	WeakReferencesTest store: 1 into: array and: set and: dictionary.
	RuntimeDiagnostics collectGarbage.
	yielded := [
		| seen |
		seen := OrderedCollection new.
		seen add: (array at: 1); add: (array at: 2).
		set do: [ :each | seen add: each ].
		dictionary keysAndValuesDo: [ :key :value | seen add: key ].
		seen reject: [ :each | each isNil ] ].
	self assert: yielded value isEmpty.
	self assert: (Transaction atomic: [ yielded value size ]) equals: 0.
	(1 to: 100) do: [ :i | WeakReferencesTest fresh: i ].
	RuntimeDiagnostics collectGarbage.
	self assert: yielded value isEmpty.
	self assert: set isEmpty.
	self assert: dictionary isEmpty
]

{ #category : #support }
WeakReferencesTest class >> store: aNumber in: aPlace and: aWeakArray [
	"One fresh object of a shared region into slot 1 of aPlace and of aWeakArray; nothing else reaches it
	once this frame has returned."
	self withoutSpeculation: [
		| object |
		object := SharedRegion create allocateDuring: [ Array with: aNumber ].
		aPlace at: 1 put: object.
		aWeakArray at: 1 put: object ]
]

{ #category : #support }
WeakReferencesTest class >> removeFrom: aPlace reading: aWeakArray [
	"F-34.3-329's transaction: it takes the only strong reference out of aPlace, collects, notes what the
	weak reference yields, and aborts."
	^ self withoutSpeculation: [
		[ Transaction atomic: [
			| read |
			aPlace at: 1 put: nil.
			RuntimeDiagnostics collectGarbage.
			read := aWeakArray at: 1.
			self note: (read isNil ifTrue: [ 'w29:cleared' ] ifFalse: [ 'w29:' , (read at: 1) printString ]).
			Error signal: 'abort the attempt' ] ]
			on: Error
			do: [ :e | e return: #aborted ] ]
]

{ #category : #tests }
WeakReferencesTest >> testAnAbortedRemovalClearsNothing [
	<conforms: 'F-34.3-329'>
	"§34.3 'an allocation made unreachable only by a tentative write: its weak reference yielding it
	inside the transaction, and still uncleared after the transaction aborts' (§28.4): the only strong
	reference stands in the process's own Array, or in a shared cell. The contents that the write displaced
	hold the object until the write is published. Once the reference is removed for good, it is cleared."
	{ Array new: 1. SharedStorage size: 1 initial: nil } do: [ :place |
		| array |
		array := WeakArray new: 1.
		WeakReferencesTest store: 1 in: place and: array.
		self assert: #aborted equals: (WeakReferencesTest removeFrom: place reading: array).
		RuntimeDiagnostics collectGarbage.
		self assert: (array at: 1) notNil.
		self assert: (array at: 1) == (place at: 1).
		place at: 1 put: nil.
		RuntimeDiagnostics collectGarbage.
		self assert: (array at: 1) isNil ].
	self assert: #(#'w29:1' #'w29:1') asArray equals: (self notesBeginningWith: 'w29:')
]

{ #category : #tasks }
WeakReferencesTest class >> readAs: aRole whatOnly: aStorage [
	"F-34.3-334's task: cell 1 of aStorage holds a fresh object, the only strong reference to it, and a
	weak array of the task refers to it. One transaction reads it weakly, collects, notes whether the slot
	still holds what it read, and stores that into an Array of the task. Answers whether the Array and the
	weak array hold the object after another collection."
	| array holder |
	Processor activeProcess name: aRole.
	array := WeakArray new: 1.
	holder := Array new: 1.
	self store: 1 in: aStorage and: array.
	self withoutSpeculation: [
		Transaction atomic: [
			| read |
			self note: 'w34:attempt'.
			read := array at: 1.
			RuntimeDiagnostics collectGarbage.
			self note: ((array at: 1) == read ifTrue: [ 'w34:kept' ] ifFalse: [ 'w34:lost' ]).
			holder at: 1 put: read ] ].
	RuntimeDiagnostics collectGarbage.
	^ (holder at: 1) notNil and: [ (array at: 1) == (holder at: 1) and: [ ((array at: 1) at: 1) = 1 ] ]
]

{ #category : #tests }
WeakReferencesTest >> testALiveTransactionKeepsWhatItHasReadWeakly [
	<conforms: 'F-34.3-334'>
	| cell script |
	"§34.3 'an attempt whose weak-reference read yielded a referent that nothing else reaches, with a
	collection forced while the attempt is live: the weak reference not cleared, the attempt not discarded
	on this account, and the referent held by what the transaction publishes' (§28.4; ADR-023 C.3 a), order
	collectionWhileTheAttemptLives: the attempt has read the object when the test takes away the last strong
	reference, in a cell that the attempt has not read, and collects. Then the attempt commits, the only
	one that there was."
	cell := SharedStorage size: 1 initial: nil.
	script := ScheduleScript named: #collectionWhileTheAttemptLives.
	script checkpoint: #atomicBeforeCommit for: 'reader334' occurrence: 1.
	script checkpoint: #collected334.
	script order: #collected334 before: #atomicBeforeCommit.
	self runSchedule: script during: [
		| task |
		task := Task execute: [ WeakReferencesTest readAs: 'reader334' whatOnly: cell ].
		Checkpoint await: #atomicBeforeCommit.
		self assert: (cell at: 1) notNil.
		cell at: 1 put: nil.
		RuntimeDiagnostics collectGarbage.
		Checkpoint reach: #collected334.
		self assert: task observation value ].
	self assert: #(#'w34:attempt' #'w34:kept') asArray equals: (self notesBeginningWith: 'w34:')
]
