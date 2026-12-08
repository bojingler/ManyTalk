"Consistent copies of shared objects (slice WS-K72; the administrator's decision D178; §3.2,
§4.14.5, §16.1, §16.3, §18.1). copy and deepCopy of an object another execution may write — one of
region 0 or of a shared region, which basicIsShared answers — read it in one transaction
(IdentityObject >> atomicCopy): the receiver's slots and its collection's array are one view, and
a commit between two of the reads retries the copy. The caller's own objects and the read-only
ones keep the path without a transaction.

- The stress: a writer commits moves of a window of four consecutive Integers in a shared
  OrderedCollection and a SharedCopyDeepFixture and additions of the next Integer to a shared Set
  and Dictionary, which grow past their capacity and replace their arrays, while a reader copies
  each outside any transaction (copy, then deepCopy); every copy is one committed state — its size,
  its elements and a lookup of each agree —, a copy that signals an error counting as a broken one.
  Before the slice the copies broke under every executor: a count or indices from one state and an
  array from another.
- The scripted interleaving: a copier held between its two reads (SharedCopyFixture's postCopy)
  while another execution commits; the copy runs again and answers the collection after the commit,
  where before it answered the removed element's nil beside the old indices. Inside the caller's
  transaction the copy joins it and the whole transaction retries.
- The cheap path, counted by #atomicEntered arrivals: owned collections, a literal array and an
  owned graph's deep copy enter no transaction; a shared receiver's copy enters one, and none of
  its own inside the caller's — the inner collections of a Bag and a Stack included.
- Where copies run: the copy is allocated where copy allocates (the caller's region, or the shared
  region allocateDuring: selects); in an actor's turn, in the members of a parallelCollect: outside
  and inside a transaction, in an atomicNested: layer and for a region-0 object the boot made
  (Level 0's guard: Conformance-LevelZero's Level0SharedCopyTest).
- deepCopy from the snapshot (IdentityObject >> deepCopy, its one test): the deep copy of a shared
  collection is its snapshot, the caller's own, a later commit does not show through it, and the
  original maps to it; a shared IdentitySet or Dictionary holding itself is rebuilt by its
  members' copies; a back-pointer a postCopy set to the copy finds the deep copy
  (SharedCopyNodeFixture); the weak collections' snapshots; a class with a deepCopyInto: of its
  own has it run over the snapshot, under the stress too (SharedCopyDeepFixture); a snapshot's
  array the caller does not own is copied before it is visited (SharedCopySkippingFixture); a
  shared object whose class answers its own deep copy keeps it, by an explicit opt-out.
- The Kernel-Shared classes: SharedDictionary copy answers a Dictionary snapshot; SharedCache,
  SharedQueue, AtomicSharedQueue, SharedReference, SharedStorageControl, SharedRegion and WriteOnce
  refuse copy, each by its own shouldNotImplement; SharedStorage, which no application reaches,
  defines the same refusal. deepCopy answers each as itself (D174 (3))."
Class {
	#name : #SharedCopyTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #invariants }
SharedCopyTest class >> isOrderedWindow: aCollection [
	"Whether aCollection, a copy of the stress's OrderedCollection, holds four consecutive
	Integers in order and its size says four."
	| elements |
	elements := aCollection asArray.
	^ aCollection size = 4
		and: [ elements size = 4
		and: [ (elements allSatisfy: [ :each | each isInteger ])
		and: [ (1 to: 3) allSatisfy: [ :index |
			(elements at: index) + 1 = (elements at: index + 1) ] ] ] ]
]

{ #category : #invariants }
SharedCopyTest class >> isSetWindow: aSet [
	"Whether aSet, a copy of the stress's Set, is 1 to n for some n of 4 or more: it enumerates n
	elements, its size says n, and it finds each of 1 to n."
	| elements |
	elements := aSet asArray.
	^ aSet size = elements size
		and: [ elements size >= 4
		and: [ (1 to: elements size) allSatisfy: [ :each | aSet includes: each ] ] ]
]

{ #category : #invariants }
SharedCopyTest class >> isDictionaryWindow: aDictionary [
	"Whether aDictionary, a copy of the stress's Dictionary, binds each of 1 to n to twice itself
	for some n of 4 or more: it enumerates n keys, its size says n, and a lookup finds each."
	| keys |
	keys := aDictionary keys asArray.
	^ aDictionary size = keys size
		and: [ keys size >= 4
		and: [ (1 to: keys size) allSatisfy: [ :each |
			(aDictionary at: each ifAbsent: [ nil ]) = (each * 2) ] ] ]
]

{ #category : #invariants }
SharedCopyTest class >> copyOf: aCollection by: aSelector satisfies: aCheck [
	"Whether aCollection's copy by aSelector, #copy or #deepCopy, passes the class-side check
	aCheck. A copy or a check that signals an Error, as a corrupt copy may, is a broken copy, which
	the stress counts rather than letting the error end the reader."
	^ [ self perform: aCheck with: (aCollection perform: aSelector) ]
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
	"An OrderedCollection, a Set, a Dictionary and a SharedCopyDeepFixture, an OrderedCollection
	whose class defines its own deepCopyInto:, of aSharedRegion, each the window 1 to 4 (the
	Dictionary binding each to twice itself)."
	^ aSharedRegion allocateDuring: [
		| dictionary |
		dictionary := Dictionary new.
		1 to: 4 do: [ :each | dictionary at: each put: each * 2 ].
		Array
			with: (OrderedCollection withAll: #(1 2 3 4))
			with: (Set withAll: #(1 2 3 4))
			with: dictionary
			with: (SharedCopyDeepFixture withAll: #(1 2 3 4)) ]
]

{ #category : #support }
SharedCopyTest >> stressCopiesBy: aSelector rounds: rounds [
	"A writer commits rounds transactions, allocating in the windows' shared region, each moving
	the OrderedCollection's window and SharedCopyDeepFixture's by one (addLast: and removeFirst)
	and adding the next Integer to the Set and to the Dictionary, which grow past their capacity —
	their arrays replaced — on the way from 4 members to 4 + rounds; a reader meanwhile makes
	rounds copies of each collection by aSelector, #copy or #deepCopy, outside any transaction.
	Answers how many copies were broken. Which of the copies overlap a commit, and whether one
	overlaps a growth, depends on the executions' timing: the stress makes them likely, and the
	scripted test below forces one overlap."
	| region windows ordered set dictionary own start writer reader |
	region := SharedRegion create.
	windows := self windowsIn: region.
	ordered := windows at: 1.
	set := windows at: 2.
	dictionary := windows at: 3.
	own := windows at: 4.
	start := SharedStorage size: 1 initial: 0.
	writer := [
		[ (start at: 1) = 0 ] whileTrue: [ ].
		region allocateDuring: [
			5 to: 4 + rounds do: [ :k |
				Transaction atomic: [
					ordered addLast: k; removeFirst.
					own addLast: k; removeFirst.
					set add: k.
					dictionary at: k put: k * 2 ] ] ].
		0 ] future.
	reader := [ | var broken |
		broken := 0.
		[ (start at: 1) = 0 ] whileTrue: [ ].
		1 to: rounds do: [ :k |
			(SharedCopyTest copyOf: ordered by: aSelector satisfies: #isOrderedWindow:)
				ifFalse: [ broken := broken + 1 ].
			(SharedCopyTest copyOf: set by: aSelector satisfies: #isSetWindow:)
				ifFalse: [ broken := broken + 1 ].
			(SharedCopyTest copyOf: dictionary by: aSelector satisfies: #isDictionaryWindow:)
				ifFalse: [ broken := broken + 1 ].
			(SharedCopyTest copyOf: own by: aSelector satisfies: #isOrderedWindow:)
				ifFalse: [ broken := broken + 1 ] ].
		broken ] future.
	start at: 1 put: 1.
	writer value.
	self assert: 4 + rounds equals: set size.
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
SharedCopyTest >> testBasicIsSharedAnswersWhetherAnotherExecutionMayWrite [
	"basicIsShared (objectIsShared): true for an object of a shared region or of region 0, whose
	slots every execution may write; false for the caller's own objects, read-only literals, values,
	immediates, classes, methods and the runtime-protected capabilities."
	| region shared |
	region := SharedRegion create.
	shared := region allocateDuring: [ Array new: 1 ].
	self assert: shared basicIsShared.
	self assert: WeakElementFixture regionZeroArray basicIsShared.
	self deny: (Array new: 1) basicIsShared.
	self deny: #(1 2 3) basicIsShared.
	self deny: 'abc' basicIsShared.
	self deny: 3 basicIsShared.
	self deny: nil basicIsShared.
	self deny: OrderedCollection basicIsShared.
	self deny: (OrderedCollection compiledMethodAt: #addLast:) basicIsShared.
	self deny: (SharedStorage size: 1 initial: nil) basicIsShared.
	self deny: region basicIsShared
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
	self deny: (own instVarNamed: 'array') basicIsShared.
	selected := other allocateDuring: [ shared copy ].
	self assert: selected basicIsShared.
	self assert: (selected instVarNamed: 'array') basicIsShared.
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
	self assert: original basicIsShared.
	copy := original copy.
	self assert: 1 equals: (self arrivalsAt: #atomicEntered).
	self deny: copy basicIsShared.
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
	self deny: (copy instVarNamed: 'array') basicIsShared.
	self assert: copy isOwnedByCaller
]

{ #category : #'tests - deepCopy' }
SharedCopyTest >> testADeepCopyOfASharedSetIsItsSnapshot [
	"A shared Set's deep copy is its snapshot, taken in one transaction and kept as it is: each of
	its members, a value, is its own deep copy, so nothing is placed again."
	| set copy |
	set := SharedRegion create allocateDuring: [ Set withAll: #(1 2 3) ].
	copy := set deepCopy.
	self assert: 1 equals: (self arrivalsAt: #atomicEntered).
	self deny: copy basicIsShared.
	self assert: copy isOwnedByCaller.
	self assert: 3 equals: copy size.
	self assert: (#(1 2 3) allSatisfy: [ :each | copy includes: each ])
]

{ #category : #'tests - deepCopy' }
SharedCopyTest >> testADeepCopyOfASharedIdentitySetHoldingItselfIsRebuilt [
	"A shared IdentitySet that holds itself: in its snapshot the original maps to the snapshot, a
	member whose copy is another object, so the snapshot is rebuilt from its members' copies, each
	placed by its own identity hash — the copy holds itself and not the original."
	| set copy |
	set := SharedRegion create allocateDuring: [ IdentitySet withAll: #(1 2) ].
	Transaction atomic: [ set add: set ].
	copy := set deepCopy.
	self assert: 2 equals: (self arrivalsAt: #atomicEntered).
	self assert: 3 equals: copy size.
	self assert: (copy includes: copy).
	self deny: (copy includes: set).
	self assert: ((copy includes: 1) and: [ copy includes: 2 ]).
	self deny: copy basicIsShared
]

{ #category : #'tests - deepCopy' }
SharedCopyTest >> testASharedObjectWhoseClassAnswersItsDeepCopyKeepsIt [
	"Only a class whose instances are their own deep copies opts out of deepCopy's snapshot, and
	explicitly: it defines deepCopiesBySnapshot to answer false itself. A SharedDictionary facade
	made while a shared region is selected is the region's, and its class answers it as its own
	deep copy (D174 (3)), with no transaction, as for a region-0 facade the boot made."
	| facade |
	facade := SharedRegion create allocateDuring: [ SharedDictionary new ].
	self assert: facade basicIsShared.
	self deny: facade deepCopiesBySnapshot.
	self assert: (SharedDictionary includesSelector: #deepCopiesBySnapshot).
	self assert: facade deepCopy == facade.
	self assert: 0 equals: (self arrivalsAt: #atomicEntered)
]

{ #category : #'tests - deepCopy' }
SharedCopyTest >> testADeepCopyOfASharedDictionaryHoldingItselfIsRebuilt [
	"A shared Dictionary that holds itself as a value: in its snapshot the original maps to the
	snapshot, a value whose copy is another object, so the snapshot is rebuilt from its keys' and
	values' copies (HashedCollection >> deepCopySnapshotIn:) — the copy holds itself and not the
	original."
	| region dictionary copy |
	region := SharedRegion create.
	dictionary := region allocateDuring: [ Dictionary new at: 1 put: #one; yourself ].
	region allocateDuring: [ Transaction atomic: [ dictionary at: 2 put: dictionary ] ].
	copy := dictionary deepCopy.
	self assert: 2 equals: (self arrivalsAt: #atomicEntered).
	self assert: 2 equals: copy size.
	self assert: #one equals: (copy at: 1).
	self assert: (copy at: 2) == copy.
	self assert: (dictionary at: 2) == dictionary.
	self assert: copy isOwnedByCaller.
	self assert: (copy instVarNamed: 'array') isOwnedByCaller
]

{ #category : #'tests - deepCopy' }
SharedCopyTest >> testABackPointerToTheCopyFindsTheDeepCopy [
	"A postCopy may point an object it made back at the copy — SharedCopyNodeFixture's points its
	child's copy at the copy, its parent —: a shared node's deep copy is its snapshot, recorded for
	itself as for the original, so the child's deep copy points at the deep copy, not at a second
	copy of the snapshot. The child's nested copy joins the snapshot's transaction."
	| region node copy |
	region := SharedRegion create.
	node := region allocateDuring: [
		| root kid |
		root := SharedCopyNodeFixture new.
		kid := SharedCopyNodeFixture new.
		root child: kid.
		kid parent: root.
		root ].
	copy := node deepCopy.
	self assert: 1 equals: (self arrivalsAt: #atomicEntered).
	self assert: copy isOwnedByCaller.
	self assert: copy child isOwnedByCaller.
	self assert: copy child parent == copy.
	self deny: copy child == node child.
	self assert: node child parent == node
]

{ #category : #'tests - deepCopy' }
SharedCopyTest >> testAClassWithItsOwnDeepCopyIsCopiedFromTheSnapshot [
	"A class that defines a deepCopyInto: of its own, sending super's (SharedCopyDeepFixture), does
	not opt out of the snapshot (deepCopiesBySnapshot): its method runs over the snapshot a shared
	receiver's deep copy takes in one transaction and answers the deep copy — the caller's own,
	marked by the method, with an array of its own, which a later commit to the original does not
	reach —, and a cycle back to the receiver finds that copy (SnapshotCopies)."
	| region fixture copy |
	region := SharedRegion create.
	fixture := region allocateDuring: [ SharedCopyDeepFixture withAll: #(1 2 3) ].
	region allocateDuring: [ Transaction atomic: [ fixture addLast: fixture ] ].
	self assert: fixture deepCopiesBySnapshot.
	self deny: fixture deepCopiesSnapshotInPlace.
	copy := fixture deepCopy.
	self assert: 2 equals: (self arrivalsAt: #atomicEntered).
	self assert: (Behavior classOf: copy) == SharedCopyDeepFixture.
	self assert: copy isDeepCopied.
	self deny: fixture isDeepCopied.
	self assert: copy isOwnedByCaller.
	self assert: (copy instVarNamed: 'array') isOwnedByCaller.
	self assert: 4 equals: copy size.
	self assert: copy last == copy.
	self assert: fixture last == fixture.
	region allocateDuring: [ Transaction atomic: [ fixture removeFirst ] ].
	self assert: 1 equals: copy first.
	self assert: 2 equals: (copy at: 2)
]

{ #category : #'tests - deepCopy' }
SharedCopyTest >> testASnapshotsArrayTheCallerDoesNotOwnIsCopiedBeforeItIsVisited [
	"A subclass's postCopy that does not send super's (SharedCopySkippingFixture) leaves the
	snapshot with the original's array: the deep copy copies it before replacing its elements, so
	the original's array is not written — it still holds the original, the copy itself — and the
	copy's array is the caller's own (OrderedCollection >> deepCopySnapshotIn:)."
	| region fixture copy |
	region := SharedRegion create.
	fixture := region allocateDuring: [ SharedCopySkippingFixture withAll: #(1 2) ].
	region allocateDuring: [ Transaction atomic: [ fixture addLast: fixture ] ].
	copy := fixture deepCopy.
	self assert: 3 equals: copy size.
	self assert: copy last == copy.
	self assert: fixture last == fixture.
	self assert: (copy instVarNamed: 'array') isOwnedByCaller.
	self deny: (copy instVarNamed: 'array') == (fixture instVarNamed: 'array')
]

{ #category : #'tests - deepCopy' }
SharedCopyTest >> testSharedWeakCollectionsAreCopiedFromOneSnapshot [
	"A shared region's WeakIdentitySet and WeakIdentityKeyDictionary: copy and deepCopy enter one
	transaction each; the copies are the caller's own, weak like the originals, hold the same
	members — the region's objects, each its own deep copy — and change independently of them."
	| region elements set dictionary setCopy dictionaryCopy deepSet deepDictionary |
	region := SharedRegion create.
	elements := region allocateDuring: [
		Array with: (WeakElementFixture number: 1) with: (WeakElementFixture number: 2) ].
	set := region allocateDuring: [
		WeakIdentitySet new add: (elements at: 1); add: (elements at: 2); yourself ].
	dictionary := region allocateDuring: [
		WeakIdentityKeyDictionary new
			at: (elements at: 1) put: 1;
			at: (elements at: 2) put: 2;
			yourself ].
	setCopy := set copy.
	dictionaryCopy := dictionary copy.
	self assert: 2 equals: (self arrivalsAt: #atomicEntered).
	self assert: (Behavior classOf: setCopy) == WeakIdentitySet.
	self assert: setCopy isOwnedByCaller.
	self assert: 2 equals: setCopy size.
	self assert: ((setCopy includes: (elements at: 1)) and: [ setCopy includes: (elements at: 2) ]).
	setCopy remove: (elements at: 1) ifAbsent: [ nil ].
	self assert: (set includes: (elements at: 1)).
	self assert: (Behavior classOf: dictionaryCopy) == WeakIdentityKeyDictionary.
	self assert: dictionaryCopy isOwnedByCaller.
	self assert: 2 equals: (dictionaryCopy at: (elements at: 2)).
	deepSet := set deepCopy.
	deepDictionary := dictionary deepCopy.
	self assert: 4 equals: (self arrivalsAt: #atomicEntered).
	self assert: deepSet isOwnedByCaller.
	self assert: ((deepSet includes: (elements at: 1)) and: [ deepSet includes: (elements at: 2) ]).
	self assert: deepDictionary isOwnedByCaller.
	self assert: 1 equals: (deepDictionary at: (elements at: 1))
]

{ #category : #'tests - contexts' }
SharedCopyTest >> testSharedBagsAndStacksCopyTheirInnerCollectionInTheSameTransaction [
	"A shared Bag's counts and a shared Stack's elements are collections of the region: their
	postCopy copies them with copy, which joins the outer copy's transaction (flattened nesting):
	one transaction a copy, the inner collections the caller's own and independent of the
	originals'. Their deep copies too."
	| region bag stack bagCopy stackCopy deepBag deepStack |
	region := SharedRegion create.
	bag := region allocateDuring: [ Bag new add: 3; add: 3; add: 4; yourself ].
	stack := region allocateDuring: [ Stack new push: 1; push: 2; yourself ].
	bagCopy := bag copy.
	stackCopy := stack copy.
	self assert: 2 equals: (self arrivalsAt: #atomicEntered).
	self assert: 2 equals: (bagCopy occurrencesOf: 3).
	self deny: (bagCopy instVarNamed: 'counts') basicIsShared.
	bagCopy add: 4.
	self assert: 1 equals: (bag occurrencesOf: 4).
	self deny: (stackCopy instVarNamed: 'elements') basicIsShared.
	self assert: 2 equals: stackCopy pop.
	self assert: 2 equals: stack top.
	deepBag := bag deepCopy.
	deepStack := stack deepCopy.
	self assert: 4 equals: (self arrivalsAt: #atomicEntered).
	self assert: 2 equals: (deepBag occurrencesOf: 3).
	self assert: (deepBag instVarNamed: 'counts') isOwnedByCaller.
	self assert: 2 equals: deepStack top.
	self assert: (deepStack instVarNamed: 'elements') isOwnedByCaller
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
	cell refuse copy, a copy having no meaning for them (their class comments say why): each class
	of them defines or inherits a Kernel-Shared copy that signals shouldNotImplement's error, the
	kernel having no class of its own for it. deepCopy answers each as itself (D174 (3)).
	SharedStorage, whose instances no application reaches, defines the same refusal."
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
		| name |
		name := (Behavior classOf: each) name.
		self
			assert: ((Behavior classOf: each) whichClassIncludesSelector: #copy) category
				= #'Kernel-Shared'
			description: 'the copy of ' , name , ' is no Kernel-Shared refusal'.
		self
			assert: (self refusalOf: [ each copy ])
				= 'This message is not appropriate for this object'
			description: name , ' does not refuse copy with shouldNotImplement'.
		self
			assert: each deepCopy == each
			description: 'the deep copy of ' , name , ' is not itself'.
		self
			deny: each deepCopiesBySnapshot
			description: name , ' does not opt out of the snapshot' ].
	self assert: (SharedStorage includesSelector: #copy).
	self assert: (SharedStorage includesSelector: #deepCopyInto:)
]

{ #category : #support }
SharedCopyTest >> refusalOf: aBlock [
	"The text of the Error aBlock signals, or nil when it signals none."
	aBlock on: Error do: [ :e | ^ e messageText ].
	^ nil
]
