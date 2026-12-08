"Consistent copies of shared objects (slice WS-K72; the administrator's decision D178; §3.2,
§4.14.5, §16.1, §16.3, §18.1). copy and deepCopy of an object another execution may write — one of
region 0 or of a shared region, which isShared answers — read it in one transaction
(IdentityObject >> atomicCopy): the receiver's slots and its collection's array are one view, and
a commit between two of the reads retries the copy. The caller's own objects and the read-only
ones keep the path without a transaction.

- The stress: a writer commits moves of a window of four consecutive Integers in a shared
  OrderedCollection, Set and Dictionary while a reader copies each outside any transaction (copy,
  then deepCopy); every copy is a window — its size, its elements and a lookup of each agree.
  Before the slice the copies broke under the parallel executor: a count or indices from one
  state and an array from another.
- The scripted interleaving: a copier held between its two reads (SharedCopyFixture's postCopy)
  while another execution commits; the copy runs again and answers the collection after the commit,
  where before it answered the removed element's nil beside the old indices. Inside the caller's
  transaction the copy joins it and the whole transaction retries.
- The cheap path, counted by #atomicEntered arrivals: owned collections, a literal array and an
  owned graph's deep copy enter no transaction; a shared receiver's copy enters one, and none of
  its own inside the caller's.
- Where copies run: the copy is allocated where copy allocates (the caller's region, or the shared
  region allocateDuring: selects); in an actor's turn, in the members of a parallelCollect: outside
  and inside a transaction, in an atomicNested: layer and for a region-0 object the boot made.
- deepCopy over the snapshot: the deep copy of a shared collection is the caller's own, a later
  commit does not show through it, and the original maps to its copy; a shared Set is rebuilt from
  one snapshot.
- The Kernel-Shared classes: SharedDictionary copy answers a Dictionary snapshot; SharedCache,
  SharedQueue, AtomicSharedQueue, SharedReference, SharedStorageControl, SharedRegion and WriteOnce
  refuse copy (shouldNotImplement); SharedStorage, which no application reaches, defines the same
  refusal. deepCopy answers each as itself (D174 (3))."
Class {
	#name : #SharedCopyTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #invariants }
SharedCopyTest class >> isOrderedWindow: aCollection [
	"Whether aCollection, a copy of the stress's OrderedCollection, holds four consecutive
	Integers in order and its size says four. An error, which a corrupt copy may signal, is false."
	^ [ | elements |
		elements := aCollection asArray.
		aCollection size = 4
			and: [ elements size = 4
			and: [ (elements allSatisfy: [ :each | each isInteger ])
			and: [ (1 to: 3) allSatisfy: [ :index |
				(elements at: index) + 1 = (elements at: index + 1) ] ] ] ] ]
		on: Error
		do: [ :e | e return: false ]
]

{ #category : #invariants }
SharedCopyTest class >> isSetWindow: aSet [
	"Whether aSet, a copy of the stress's Set, enumerates four elements, its size says four, and it
	finds each of four consecutive Integers. An error is false."
	^ [ | elements low |
		elements := aSet asArray.
		low := elements inject: elements first into: [ :min :each | min min: each ].
		aSet size = 4
			and: [ elements size = 4
			and: [ (low to: low + 3) allSatisfy: [ :each | aSet includes: each ] ] ] ]
		on: Error
		do: [ :e | e return: false ]
]

{ #category : #invariants }
SharedCopyTest class >> isDictionaryWindow: aDictionary [
	"Whether aDictionary, a copy of the stress's Dictionary, enumerates four keys, its size says
	four, and it finds each of four consecutive Integers bound to twice itself. An error is false."
	^ [ | keys low |
		keys := aDictionary keys asArray.
		low := keys inject: keys first into: [ :min :each | min min: each ].
		aDictionary size = 4
			and: [ keys size = 4
			and: [ (low to: low + 3) allSatisfy: [ :each |
				(aDictionary at: each ifAbsent: [ nil ]) = (each * 2) ] ] ] ]
		on: Error
		do: [ :e | e return: false ]
]

{ #category : #support }
SharedCopyTest >> arrivalsAt: aSymbol [
	"How many times the checkpoint aSymbol was passed since the test began, by any process (an
	arrival is never rolled back, ADR-019 P)."
	^ RuntimeDiagnostics checkpointTrace count: [ :each | each == aSymbol ]
]

{ #category : #support }
SharedCopyTest >> windowsIn: aSharedRegion [
	"An OrderedCollection, a Set and a Dictionary of aSharedRegion, each the window 1 to 4 (the
	Dictionary binding each to twice itself)."
	^ aSharedRegion allocateDuring: [
		| dictionary |
		dictionary := Dictionary new.
		1 to: 4 do: [ :each | dictionary at: each put: each * 2 ].
		Array
			with: (OrderedCollection withAll: #(1 2 3 4))
			with: (Set withAll: #(1 2 3 4))
			with: dictionary ]
]

{ #category : #support }
SharedCopyTest >> stressCopiesBy: aSelector rounds: rounds [
	"A writer moves each window by one, rounds times, in one transaction each — addLast: and
	removeFirst, add: and remove:, at:put: and removeKey: —, allocating in the windows' shared
	region; a reader meanwhile makes rounds copies of each window by aSelector, #copy or #deepCopy,
	outside any transaction. Answers how many copies were no window."
	| region windows ordered set dictionary start writer reader |
	region := SharedRegion create.
	windows := self windowsIn: region.
	ordered := windows at: 1.
	set := windows at: 2.
	dictionary := windows at: 3.
	start := SharedStorage size: 1 initial: 0.
	writer := [
		[ (start at: 1) = 0 ] whileTrue: [ ].
		region allocateDuring: [
			5 to: 4 + rounds do: [ :k |
				Transaction atomic: [
					ordered addLast: k; removeFirst.
					set add: k; remove: k - 4.
					dictionary at: k put: k * 2; removeKey: k - 4 ] ] ].
		0 ] future.
	reader := [ | var broken |
		broken := 0.
		[ (start at: 1) = 0 ] whileTrue: [ ].
		1 to: rounds do: [ :k |
			(SharedCopyTest isOrderedWindow: (ordered perform: aSelector))
				ifFalse: [ broken := broken + 1 ].
			(SharedCopyTest isSetWindow: (set perform: aSelector))
				ifFalse: [ broken := broken + 1 ].
			(SharedCopyTest isDictionaryWindow: (dictionary perform: aSelector))
				ifFalse: [ broken := broken + 1 ] ].
		broken ] future.
	start at: 1 put: 1.
	writer value.
	^ reader value
]

{ #category : #'tests - stress' }
SharedCopyTest >> testCopiesOfSharedCollectionsUnderCommitsKeepTheirInvariants [
	"D178 (1): every copy a reader makes outside any transaction, while a writer commits, is one
	state of the window — never a count from one commit and an array from another."
	self assert: 0 equals: (self stressCopiesBy: #copy rounds: 300)
]

{ #category : #'tests - stress' }
SharedCopyTest >> testDeepCopiesOfSharedCollectionsUnderCommitsKeepTheirInvariants [
	"D178 (1): every deep copy a reader makes outside any transaction, while a writer commits, is
	one state of the window: its snapshot is taken in one transaction."
	self assert: 0 equals: (self stressCopiesBy: #deepCopy rounds: 300)
]

{ #category : #'tests - interleaving' }
SharedCopyTest >> testACommitBetweenTheReadsOfACopyRetriesIt [
	"D178 (1), scripted (§16.3, §16.5): a copier copies a shared SharedCopyFixture outside any
	transaction and is held in its postCopy, its slots read and its array not yet; another
	execution removes the first element and commits; resumed, the copier's read of the array cannot
	join its view, so the copy runs again — postCopy twice — and answers the collection after the
	commit. Before the slice it answered the removed element's nil beside the old indices."
	| region fixture script var printed |
	region := SharedRegion create.
	fixture := region allocateDuring: [ SharedCopyFixture withAll: #(1 2 3) ].
	script := ScheduleScript named: #copyBetweenItsReads.
	script checkpoint: #copyShallowDone for: 'copier' occurrence: 1.
	script checkpoint: #removed.
	script order: #removed before: #copyShallowDone.
	self runSchedule: script during: [
		| copier |
		copier := [
			Processor activeProcess name: 'copier'.
			fixture copy asArray printString ] future.
		Checkpoint await: #copyShallowDone.
		Transaction atomic: [ fixture removeFirst ].
		Checkpoint reach: #removed.
		printed := copier value ].
	self assert: '#(2 3)' equals: printed.
	self assert: 2 equals: (self arrivalsAt: #copyShallowDone).
	self assert: 1 equals: (self arrivalsAt: #atomicRetrying)
]

{ #category : #'tests - interleaving' }
SharedCopyTest >> testACopyInsideATransactionJoinsItAndRetriesWithIt [
	"D178 (1), scripted (§18.1, §16.5): the copier copies the fixture inside its own Transaction
	atomic:, so the copy joins that transaction — no attempt of its own —, and the commit between
	its reads retries the whole transaction, which answers the collection after the commit: the
	copier's two attempts and the remover's one are the only entries."
	| region fixture script var printed |
	region := SharedRegion create.
	fixture := region allocateDuring: [ SharedCopyFixture withAll: #(1 2 3) ].
	script := ScheduleScript named: #copyJoinsTheCallersTransaction.
	script checkpoint: #copyShallowDone for: 'copier' occurrence: 1.
	script checkpoint: #removed.
	script order: #removed before: #copyShallowDone.
	self runSchedule: script during: [
		| copier |
		copier := [
			Processor activeProcess name: 'copier'.
			Transaction atomic: [ fixture copy asArray printString ] ] future.
		Checkpoint await: #copyShallowDone.
		Transaction atomic: [ fixture removeFirst ].
		Checkpoint reach: #removed.
		printed := copier value ].
	self assert: '#(2 3)' equals: printed.
	self assert: 2 equals: (self arrivalsAt: #copyShallowDone).
	self assert: 1 equals: (self arrivalsAt: #atomicRetrying).
	self assert: 3 equals: (self arrivalsAt: #atomicEntered)
]

{ #category : #tests }
SharedCopyTest >> testIsSharedAnswersWhetherAnotherExecutionMayWrite [
	"isShared (objectIsShared): true for an object of a shared region or of region 0, whose slots
	every execution may write; false for the caller's own objects, read-only literals, values,
	immediates, classes, methods and the runtime-protected capabilities."
	| region shared |
	region := SharedRegion create.
	shared := region allocateDuring: [ Array new: 1 ].
	self assert: shared isShared.
	self assert: WeakElementFixture regionZeroArray isShared.
	self deny: (Array new: 1) isShared.
	self deny: #(1 2 3) isShared.
	self deny: 'abc' isShared.
	self deny: 3 isShared.
	self deny: nil isShared.
	self deny: OrderedCollection isShared.
	self deny: (OrderedCollection compiledMethodAt: #addLast:) isShared.
	self deny: (SharedStorage size: 1 initial: nil) isShared.
	self deny: region isShared
]

{ #category : #tests }
SharedCopyTest >> testOwnedAndReadOnlyReceiversAreCopiedWithoutATransaction [
	"The cheap path: the caller's own collections, a literal array (its own copy) and the deep copy
	of an owned graph enter no transaction."
	| literal ordered set dictionary graph |
	literal := #(1 2 3).
	ordered := OrderedCollection withAll: #(1 2 3).
	set := Set withAll: (1 to: 10).
	dictionary := Dictionary new.
	dictionary at: #a put: 1.
	self assert: literal copy == literal.
	self assert: #(1 2 3) equals: ordered copy asArray.
	self assert: 10 equals: set copy size.
	self assert: 1 equals: (dictionary copy at: #a).
	graph := OrderedCollection with: ordered with: set with: dictionary.
	self assert: 3 equals: graph deepCopy size.
	self assert: 0 equals: (self arrivalsAt: #atomicEntered)
]

{ #category : #tests }
SharedCopyTest >> testASharedReceiverIsCopiedInOneTransaction [
	"Outside a transaction a shared collection's copy enters one; the copy is the caller's own and
	independent of the original."
	| shared copy |
	shared := SharedRegion create allocateDuring: [ OrderedCollection withAll: #(1 2 3) ].
	copy := shared copy.
	self assert: 1 equals: (self arrivalsAt: #atomicEntered).
	self assert: #(1 2 3) equals: copy asArray.
	self assert: copy isOwnedByCaller.
	copy addLast: 4.
	Transaction atomic: [ shared at: 1 put: 9 ].
	self assert: #(1 2 3 4) equals: copy asArray.
	self assert: #(9 2 3) equals: shared asArray
]

{ #category : #tests }
SharedCopyTest >> testACopyInsideATransactionIsPartOfIt [
	"Inside the caller's transaction the copy joins it (flattened nesting, §18.1): it sees the
	transaction's own write, and no other attempt is entered."
	| shared copy |
	shared := SharedRegion create allocateDuring: [ OrderedCollection withAll: #(1 2 3) ].
	copy := Transaction atomic: [
		shared at: 1 put: 9.
		shared copy ].
	self assert: #(9 2 3) equals: copy asArray.
	self assert: 1 equals: (self arrivalsAt: #atomicEntered)
]

{ #category : #tests }
SharedCopyTest >> testTheCopyIsAllocatedWhereCopyAllocates [
	"§4.12.2: a shared receiver's copy, the transaction's allocation, outlives its commit in the
	caller's allocation domain: the caller's own region by default, the shared region
	allocateDuring: selects otherwise — its array too."
	| shared other own selected |
	shared := SharedRegion create allocateDuring: [ OrderedCollection withAll: #(1 2 3) ].
	other := SharedRegion create.
	own := shared copy.
	self assert: own isOwnedByCaller.
	self deny: (own instVarNamed: 'array') isShared.
	selected := other allocateDuring: [ shared copy ].
	self assert: selected isShared.
	self assert: (selected instVarNamed: 'array') isShared.
	self deny: (selected instVarNamed: 'array') == (shared instVarNamed: 'array').
	self assert: #(1 2 3) equals: selected asArray
]

{ #category : #'tests - contexts' }
SharedCopyTest >> testACopyInAnActorsTurnRunsItsTransaction [
	"An actor's turn may run a transaction (only a turn's start inside one is refused): its copy of
	a shared collection the message carries enters one."
	| shared actor |
	shared := SharedRegion create allocateDuring: [ OrderedCollection withAll: #(1 2 3) ].
	actor := (Actor spawn: SharedCopyActorFixture) reference.
	self assert: '#(1 2 3)' equals: (actor request: #printedCopyOf: with: shared) value.
	self assert: 1 equals: (self arrivalsAt: #atomicEntered)
]

{ #category : #'tests - contexts' }
SharedCopyTest >> testCopiesInTheMembersOfAParallelCollect [
	"Outside a transaction each member of a parallelCollect:, a child of its own, copies a shared
	collection in a transaction of its own; inside one each member's copy joins the member's closed
	child transaction (§20.1), and so does a copy in an atomicNested: layer (§20.14)."
	| shared outside before inside nested |
	shared := SharedRegion create allocateDuring: [ OrderedCollection withAll: #(1 2 3) ].
	outside := #(1 2 3) parallelCollect: [ :each | shared copy size + each ].
	self assert: #(4 5 6) equals: outside asArray.
	self assert: 3 equals: (self arrivalsAt: #atomicEntered).
	before := self arrivalsAt: #atomicEntered.
	inside := Transaction atomic: [ #(1 2 3) parallelCollect: [ :each | shared copy size + each ] ].
	self assert: #(4 5 6) equals: inside asArray.
	nested := Transaction atomic: [ Transaction atomicNested: [ shared copy asArray ] ].
	self assert: #(1 2 3) equals: nested.
	self assert: before + 2 equals: (self arrivalsAt: #atomicEntered)
]

{ #category : #'tests - contexts' }
SharedCopyTest >> testARegionZeroObjectIsCopiedInATransaction [
	"A region-0 object the boot made is shared too: its copy enters a transaction and is the
	caller's own."
	| original copy |
	original := WeakElementFixture regionZeroArray.
	self assert: original isShared.
	copy := original copy.
	self assert: 1 equals: (self arrivalsAt: #atomicEntered).
	self deny: copy isShared.
	self assert: original size equals: copy size
]

{ #category : #'tests - deepCopy' }
SharedCopyTest >> testADeepCopyOfASharedCollectionIsTheCallersOwn [
	"D178 (1): the receiver's snapshot is taken in one transaction and the deep part runs over it
	outside. The deep copy's array is the caller's own, so a later commit to the original does not
	show through it — before the slice it was the original's array, a referent the caller does not
	own (D174 (3)) — and the original, recorded as the copy's, maps to the copy: the collection
	that holds itself holds its copy."
	| shared copy |
	shared := SharedRegion create allocateDuring: [ OrderedCollection withAll: #(1 2 3) ].
	Transaction atomic: [ shared at: 3 put: shared ].
	copy := shared deepCopy.
	self assert: 2 equals: (self arrivalsAt: #atomicEntered).
	Transaction atomic: [ shared at: 1 put: 9 ].
	self assert: 1 equals: copy first.
	self assert: copy last == copy.
	self deny: (copy instVarNamed: 'array') isShared.
	self assert: copy isOwnedByCaller
]

{ #category : #'tests - deepCopy' }
SharedCopyTest >> testADeepCopyOfASharedSetIsRebuiltFromOneSnapshot [
	"A shared Set's deep copy is rebuilt from the members of one snapshot, each placed by its own
	hash, and is the caller's own."
	| set copy |
	set := SharedRegion create allocateDuring: [ Set withAll: #(1 2 3) ].
	copy := set deepCopy.
	self assert: 1 equals: (self arrivalsAt: #atomicEntered).
	self deny: copy isShared.
	self assert: 3 equals: copy size.
	self assert: (#(1 2 3) allSatisfy: [ :each | copy includes: each ])
]

{ #category : #'tests - Kernel-Shared' }
SharedCopyTest >> testASharedDictionarysCopyIsADictionarySnapshot [
	"SharedDictionary copy answers an owned Dictionary of its entries, read in one transaction as
	collect: and select: read them: a change through either does not show through the other.
	deepCopy answers the facade itself."
	| shared copy |
	shared := SharedDictionary new.
	shared at: #a put: 1.
	shared at: #b put: 2.
	copy := shared copy.
	self assert: (Behavior classOf: copy) == Dictionary.
	self assert: 2 equals: copy size.
	self assert: 1 equals: (copy at: #a).
	copy at: #c put: 3.
	self deny: (shared includesKey: #c).
	shared at: #d put: 4.
	self deny: (copy includesKey: #d).
	self assert: shared deepCopy == shared
]

{ #category : #'tests - Kernel-Shared' }
SharedCopyTest >> testTheOtherSharedFacilitiesRefuseCopy [
	"A cache, a queue of either kind, a reference, a storage's control, a region and a write-once
	cell refuse copy, a copy having no meaning for them (their class comments say why); deepCopy
	answers each as itself (D174 (3)). SharedStorage, whose instances no application reaches,
	defines the same refusal."
	| facilities |
	facilities := OrderedCollection new.
	facilities
		add: SharedCache new;
		add: SharedQueue new;
		add: (AtomicSharedQueue new: 4);
		add: (SharedStorage size: 1 initial: nil);
		add: (SharedStorage managedSize: 1 initial: nil);
		add: SharedRegion create;
		add: (WriteOnce rule: [ 3 ]).
	facilities do: [ :each |
		self should: [ each copy ] raise: Error.
		self assert: each deepCopy == each ].
	self assert: (SharedStorage includesSelector: #copy).
	self assert: (SharedStorage includesSelector: #deepCopyInto:)
]
