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
  transaction the copy joins it and the whole transaction retries. Under an allocation lease with a
  quota the copy that met the conflict is charged nothing and the copy of the second attempt once.
- The cheap path, counted by #atomicEntered arrivals: owned collections, a literal array and an
  owned graph's deep copy enter no transaction; a shared receiver's copy enters one, and none of
  its own inside the caller's — the inner collections of a Bag and a Stack included.
- Where copies run: the copy is allocated where copy allocates (the caller's region, or the shared
  region allocateDuring: selects); in an actor's turn, in the members of a parallelCollect: outside
  and inside a transaction, in an atomicNested: layer and for a region-0 object the boot made
  (Level 0's guard: Conformance-LevelZero's Level0SharedCopyTest).
- deepCopy of a shared graph (D180; slice WS-K75): reading suffices, so every object of a region
  the walk reaches is copied into the caller's allocation domain, and the whole graph is read in
  one transaction once it reaches an object another execution may write (DeepCopies): the stress;
  an invariant a writer keeps across two shared cells, which a deep copy of an owned Array holding
  both never sees broken; sharing and cycles across the owned and the shared objects; the deep copy
  of a shared collection is the caller's, a later commit does not show through it, and the
  original maps to it; a shared IdentitySet or Dictionary holding itself is rebuilt by its members'
  copies; a back-pointer finds the deep copy (SharedCopyNodeFixture); the weak collections; a class
  with a deepCopyInto: of its own has it run inside the transaction, under the stress too
  (SharedCopyDeepFixture); a class whose postCopy keeps the original's array still gets an array of
  its own, deepCopy running no postCopy (SharedCopySkippingFixture); a shared object whose class
  answers its own deep copy keeps it, by an explicit opt-out, and no transaction is entered for it;
  a deepCopyInto: that makes an actor request is refused inside the transaction.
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
SharedCopyTest >> isCallersOwn: anObject [
	"Whether anObject is an object of the test process's own region (RuntimeDiagnostics ownerOf:):
	neither region 0's nor a shared region's, read-only nor runtime-protected."
	| owner |
	owner := RuntimeDiagnostics ownerOf: anObject.
	^ (owner at: 1) == #process
		and: [ (owner at: 2) = ((RuntimeDiagnostics ownerOf: (Array new: 1)) at: 2) ]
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
	one state of the window: the walk reads the collection and its array in one transaction (D180)."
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

{ #category : #'tests - interleaving' }
SharedCopyTest >> testACopyThatMeetsAConflictChargesItsLeaseOnce [
	"§28.2, §16.5 (ADR-018 C.6, ADR-019 C.6), scripted: under an allocation lease with a quota of 100
	words the copier copies a shared Array of 8 elements in its transaction. Between its read of the
	first element and the copy another execution writes that element, so the copy meets the conflict
	after it has allocated. It gives its 10 words back, and the attempt, which runs again, does not
	give them back a second time. The copy of the second attempt is charged: 90 words are left, and
	not a word more."
	| region original destination script var seen |
	region := SharedRegion create.
	original := region allocateDuring: [ Array new: 8 ].
	destination := OwnedRegion create.
	script := ScheduleScript named: #copyRetriedUnderAQuota.
	script checkpoint: #elementRead for: 'copier' occurrence: 1.
	script checkpoint: #elementWritten.
	script order: #elementWritten before: #elementRead.
	self runSchedule: script during: [
		TaskScope run: [ :scope |
			| copier |
			copier := scope
				fork: [ :authority | | lease copy |
					Processor activeProcess name: 'copier'.
					lease := authority allocationNamed: #growth.
					copy := Transaction atomic: [
						original at: 1.
						Checkpoint reach: #elementRead.
						lease allocateDuring: [ original shallowCopy ] ].
					((Array with: (copy at: 1)) , (#(88 0) collect: [ :size |
						[ lease allocateDuring: [ Array new: size ]. #made ]
							on: ResourceExhausted
							do: [ :e | e return: #exhausted ] ])) asLiteralArray ]
				under: ((AllocationRequest into: destination named: #growth) withQuota: 100).
			Checkpoint await: #elementRead.
			original at: 1 put: 7.
			Checkpoint reach: #elementWritten.
			seen := copier value ] ].
	self assert: #(7 #made #exhausted) equals: seen.
	self assert: 2 equals: (self arrivalsAt: #elementRead).
	self assert: 1 equals: (self arrivalsAt: #atomicRetrying)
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
	self assert: #(1 2 3) asArray equals: ordered copy asArray.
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
	self assert: #(1 2 3) asArray equals: copy asArray.
	self assert: (self isCallersOwn: copy).
	copy addLast: 4.
	Transaction atomic: [ shared at: 1 put: 9 ].
	self assert: #(1 2 3 4) asArray equals: copy asArray.
	self assert: #(9 2 3) asArray equals: shared asArray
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
	self assert: #(9 2 3) asArray equals: copy asArray.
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
	self assert: (self isCallersOwn: own).
	self deny: (own instVarNamed: 'array') basicIsShared.
	selected := other allocateDuring: [ shared copy ].
	self assert: selected basicIsShared.
	self assert: (selected instVarNamed: 'array') basicIsShared.
	self deny: (selected instVarNamed: 'array') == (shared instVarNamed: 'array').
	self assert: #(1 2 3) asArray equals: selected asArray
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
	self assert: #(4 5 6) asArray equals: outside asArray.
	self assert: 3 equals: (self arrivalsAt: #atomicEntered).
	before := self arrivalsAt: #atomicEntered.
	inside := Transaction atomic: [ #(1 2 3) parallelCollect: [ :each | shared copy size + each ] ].
	self assert: #(4 5 6) asArray equals: inside asArray.
	nested := Transaction atomic: [ Transaction atomicNested: [ shared copy asArray ] ].
	self assert: #(1 2 3) asArray equals: nested.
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
	"D180: the walk reads the shared collection and its array in one transaction and copies both,
	so the deep copy's array is the caller's own and a later commit to the original does not show
	through it; the original, recorded as the copy's, maps to the copy: the collection that holds
	itself holds its copy."
	| shared copy |
	shared := SharedRegion create allocateDuring: [ OrderedCollection withAll: #(1 2 3) ].
	Transaction atomic: [ shared at: 3 put: shared ].
	copy := shared deepCopy.
	self assert: 2 equals: (self arrivalsAt: #atomicEntered).
	Transaction atomic: [ shared at: 1 put: 9 ].
	self assert: 1 equals: copy first.
	self assert: copy last == copy.
	self deny: (copy instVarNamed: 'array') basicIsShared.
	self assert: (self isCallersOwn: copy)
]

{ #category : #'tests - deepCopy' }
SharedCopyTest >> testADeepCopyOfASharedSetIsReadInOneTransaction [
	"A shared Set's deep copy is read in one transaction: a new Set of the caller's holding its
	members, values, each its own deep copy."
	| set copy |
	set := SharedRegion create allocateDuring: [ Set withAll: #(1 2 3) ].
	copy := set deepCopy.
	self assert: 1 equals: (self arrivalsAt: #atomicEntered).
	self deny: copy basicIsShared.
	self assert: (self isCallersOwn: copy).
	self assert: 3 equals: copy size.
	self assert: (#(1 2 3) allSatisfy: [ :each | copy includes: each ])
]

{ #category : #'tests - deepCopy' }
SharedCopyTest >> testADeepCopyOfASharedIdentitySetHoldingItselfIsRebuilt [
	"A shared IdentitySet that holds itself: the copy is built from its members' copies, each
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
	"Only a class whose instances are their own deep copies opts out of deepCopy's reading, and
	explicitly: it defines deepCopiesBySnapshot to answer false itself. A SharedDictionary facade
	made while a shared region is selected is the region's, and its class answers it as its own
	deep copy (D174 (3)), with no transaction, as for a region-0 facade the boot made. So do the
	system's facilities Smalltalk and Transcript, region-0 objects (D180), alone and as the
	referents of an owned Array. Processor is one of them, kept as a referent, and refused alone as a
	protected runtime object (§28.2), with no transaction either."
	| facade facilities copy |
	facade := SharedRegion create allocateDuring: [ SharedDictionary new ].
	self assert: facade basicIsShared.
	self deny: facade deepCopiesBySnapshot.
	self assert: (SharedDictionary includesSelector: #deepCopiesBySnapshot).
	self assert: facade deepCopy == facade.
	facilities := Array with: Smalltalk with: Transcript with: Processor with: facade.
	self assert: (facilities allSatisfy: [ :each | each basicIsProtected or: [ each deepCopy == each ] ]).
	self should: [ Processor deepCopy ] raise: ProtectedObjectError.
	self should: [ Processor copy ] raise: ProtectedObjectError.
	copy := facilities deepCopy.
	self deny: copy == facilities.
	1 to: facilities size do: [ :index | self assert: (copy at: index) == (facilities at: index) ].
	self assert: 0 equals: (self arrivalsAt: #atomicEntered)
]

{ #category : #'tests - deepCopy' }
SharedCopyTest >> testADeepCopyOfASharedDictionaryHoldingItselfIsRebuilt [
	"A shared Dictionary that holds itself as a value: the copy is built from its keys' and values'
	copies (HashedCollection >> deepCopyInto:) — the copy holds itself and not the original."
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
	self assert: (self isCallersOwn: copy).
	self assert: (self isCallersOwn: (copy instVarNamed: 'array'))
]

{ #category : #'tests - deepCopy' }
SharedCopyTest >> testABackPointerToTheCopyFindsTheDeepCopy [
	"A postCopy may point an object it made back at the copy — SharedCopyNodeFixture's points its
	child's copy at the copy, its parent —: deepCopy runs no postCopy, and the copy, recorded for the
	original before its slots are visited, is what the child's copied parent slot finds. One
	transaction holds the whole walk."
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
	self assert: (self isCallersOwn: copy).
	self assert: (self isCallersOwn: copy child).
	self assert: copy child parent == copy.
	self deny: copy child == node child.
	self assert: node child parent == node
]

{ #category : #'tests - deepCopy' }
SharedCopyTest >> testAClassWithItsOwnDeepCopyRunsItInsideTheTransaction [
	"A class that defines a deepCopyInto: of its own, sending super's (SharedCopyDeepFixture), does
	not opt out of deepCopy's reading (deepCopiesBySnapshot): its method runs over the shared
	receiver inside the walk's one transaction and answers the deep copy — the caller's own, marked
	by the method, with an array of its own, which a later commit to the original does not reach
	—, and a cycle back to the receiver finds that copy."
	| region fixture copy |
	region := SharedRegion create.
	fixture := region allocateDuring: [ SharedCopyDeepFixture withAll: #(1 2 3) ].
	region allocateDuring: [ Transaction atomic: [ fixture addLast: fixture ] ].
	self assert: fixture deepCopiesBySnapshot.
	copy := fixture deepCopy.
	self assert: 2 equals: (self arrivalsAt: #atomicEntered).
	self assert: (Behavior classOf: copy) == SharedCopyDeepFixture.
	self assert: copy isDeepCopied.
	self deny: fixture isDeepCopied.
	self assert: (self isCallersOwn: copy).
	self assert: (self isCallersOwn: (copy instVarNamed: 'array')).
	self assert: 4 equals: copy size.
	self assert: copy last == copy.
	self assert: fixture last == fixture.
	region allocateDuring: [ Transaction atomic: [ fixture removeFirst ] ].
	self assert: 1 equals: copy first.
	self assert: 2 equals: (copy at: 2)
]

{ #category : #'tests - deepCopy' }
SharedCopyTest >> testTheOriginalsArrayIsCopiedNotWritten [
	"A subclass whose postCopy does not send super's (SharedCopySkippingFixture) would leave a copy
	with the original's array; deepCopy runs no postCopy and copies the array as a referent, so the
	original's array is not written — it still holds the original, the copy itself — and the copy's
	array is the caller's own."
	| region fixture copy |
	region := SharedRegion create.
	fixture := region allocateDuring: [ SharedCopySkippingFixture withAll: #(1 2) ].
	region allocateDuring: [ Transaction atomic: [ fixture addLast: fixture ] ].
	copy := fixture deepCopy.
	self assert: 3 equals: copy size.
	self assert: copy last == copy.
	self assert: fixture last == fixture.
	self assert: (self isCallersOwn: (copy instVarNamed: 'array')).
	self deny: (copy instVarNamed: 'array') == (fixture instVarNamed: 'array')
]

{ #category : #'tests - deepCopy' }
SharedCopyTest >> testSharedWeakCollectionsAreCopiedInOneTransaction [
	"A shared region's WeakIdentitySet and WeakIdentityKeyDictionary: copy and deepCopy enter one
	transaction each; the copies are the caller's own, weak like the originals, and change
	independently of them. copy holds the same members; deepCopy copies them, objects of the shared
	region (D180), so a deep copy of an Array holding the elements and both collections — one
	transaction — holds the elements' copies, strongly through the copied Array, and the copied
	collections hold those copies and no original."
	| region elements set dictionary setCopy dictionaryCopy deep copiedElements deepSet
	  deepDictionary |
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
	self assert: (self isCallersOwn: setCopy).
	self assert: 2 equals: setCopy size.
	self assert: ((setCopy includes: (elements at: 1)) and: [ setCopy includes: (elements at: 2) ]).
	setCopy remove: (elements at: 1) ifAbsent: [ nil ].
	self assert: (set includes: (elements at: 1)).
	self assert: (Behavior classOf: dictionaryCopy) == WeakIdentityKeyDictionary.
	self assert: (self isCallersOwn: dictionaryCopy).
	self assert: 2 equals: (dictionaryCopy at: (elements at: 2)).
	deep := (Array with: elements with: set with: dictionary) deepCopy.
	self assert: 3 equals: (self arrivalsAt: #atomicEntered).
	copiedElements := deep at: 1.
	deepSet := deep at: 2.
	deepDictionary := deep at: 3.
	self assert: (self isCallersOwn: copiedElements).
	self deny: (copiedElements at: 1) == (elements at: 1).
	self assert: (self isCallersOwn: deepSet).
	self assert: (copiedElements allSatisfy: [ :each | deepSet includes: each ]).
	self deny: (elements anySatisfy: [ :each | deepSet includes: each ]).
	self assert: (self isCallersOwn: deepDictionary).
	self assert: 1 equals: (deepDictionary at: (copiedElements at: 1)).
	self assert: nil equals: (deepDictionary at: (elements at: 1) ifAbsent: [ nil ])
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
	self assert: (self isCallersOwn: (deepBag instVarNamed: 'counts')).
	self assert: 2 equals: deepStack top.
	self assert: (self isCallersOwn: (deepStack instVarNamed: 'elements'))
]

{ #category : #'tests - deepCopy' }
SharedCopyTest >> testADeepCopySeesTwoSharedCellsInOneMoment [
	"D180, the one moment: a writer keeps an invariant across two OrderedCollections of a shared
	region — together they hold 1 to 6, each once —, moving an element from one to the other in each
	of its transactions, while a reader deep-copies an owned Array holding both, outside any
	transaction. Every copy holds 1 to 6 once each: its walk read both cells in one transaction.
	Until D180 the owned Array's deep copy answered the two cells as themselves, and copying them
	one by one could see an element in both or in neither."
	| region left right start writer reader |
	region := SharedRegion create.
	left := region allocateDuring: [ OrderedCollection withAll: #(1 2 3) ].
	right := region allocateDuring: [ OrderedCollection withAll: #(4 5 6) ].
	start := SharedStorage size: 1 initial: 0.
	writer := [
		[ (start at: 1) = 0 ] whileTrue: [ ].
		region allocateDuring: [
			1 to: 300 do: [ :k |
				Transaction atomic: [
					k odd
						ifTrue: [ right addLast: left removeFirst ]
						ifFalse: [ left addLast: right removeFirst ] ] ] ].
		0 ] future.
	reader := [ | var broken |
		broken := 0.
		[ (start at: 1) = 0 ] whileTrue: [ ].
		1 to: 300 do: [ :k |
			| copy var all |
			copy := (Array with: left with: right) deepCopy.
			all := (copy at: 1) asArray , (copy at: 2) asArray.
			(all size = 6 and: [ (1 to: 6) allSatisfy: [ :each | all includes: each ] ])
				ifFalse: [ broken := broken + 1 ] ].
		broken ] future.
	start at: 1 put: 1.
	writer value.
	self assert: 0 equals: reader value.
	self assert: 6 equals: left size + right size
]

{ #category : #'tests - deepCopy' }
SharedCopyTest >> testSharingAndCyclesAcrossTheOwnedAndTheSharedObjects [
	"D180: an owned Array holds a shared region's OrderedCollection twice, an owned
	OrderedCollection holding it again, and a region-0 WeakArray; the shared collection holds
	itself and another of the region. The deep copy — one transaction — copies each object once:
	the shared collection's copy fills all three places and holds itself, the other copied with it,
	every copy the caller's own and none the region's."
	| region inner outer owned zero root copy copiedOuter |
	region := SharedRegion create.
	inner := region allocateDuring: [ OrderedCollection with: 1 ].
	outer := region allocateDuring: [ OrderedCollection with: inner ].
	region allocateDuring: [ Transaction atomic: [ outer add: outer ] ].
	owned := OrderedCollection with: outer.
	zero := WeakElementFixture regionZeroArray.
	root := Array with: outer with: outer with: owned with: zero.
	copy := root deepCopy.
	self assert: 2 equals: (self arrivalsAt: #atomicEntered).
	copiedOuter := copy at: 1.
	self deny: copiedOuter == outer.
	self assert: (copy at: 2) == copiedOuter.
	self assert: (copy at: 3) first == copiedOuter.
	self assert: (copiedOuter at: 2) == copiedOuter.
	self deny: copiedOuter first == inner.
	self assert: #(1) asArray equals: copiedOuter first asArray.
	self deny: (copy at: 4) == zero.
	self assert: ((Array with: copiedOuter with: copiedOuter first with: (copy at: 3) with: (copy at: 4))
		allSatisfy: [ :each | self isCallersOwn: each ]).
	self assert: (outer at: 2) == outer
]

{ #category : #'tests - deepCopy' }
SharedCopyTest >> testTheDeepCopyIsAllocatedWhereTheCallerAllocates [
	"D180, §4.12.2: the copies go where the result goes — the caller's own region by default, the
	region allocateDuring: selects otherwise: a shared one, where the walk runs inside one
	transaction from the start, or an owned one, where an owned graph needs none —, each a new
	object. A documented limit: an owned root's graph cannot be copied into a shared region, the
	walk's map, allocated there, would hold the root (BoundaryViolation)."
	| shared other root owned own selected placed |
	shared := SharedRegion create allocateDuring: [
		OrderedCollection with: (OrderedCollection with: 1) ].
	other := SharedRegion create.
	root := Array with: shared.
	own := root deepCopy.
	self assert: (self isCallersOwn: own).
	self assert: (self isCallersOwn: own first).
	self assert: (self isCallersOwn: own first first).
	selected := other allocateDuring: [ shared deepCopy ].
	self assert: 2 equals: (self arrivalsAt: #atomicEntered).
	self deny: selected == shared.
	self assert: selected basicIsShared.
	self deny: selected first == shared first.
	self assert: selected first basicIsShared.
	self assert: #(1) asArray equals: (Transaction atomic: [ selected first asArray ]).
	owned := OwnedRegion create.
	placed := owned allocateDuring: [ (Array with: (OrderedCollection with: 2)) deepCopy ].
	self assert: 3 equals: (self arrivalsAt: #atomicEntered).
	self deny: placed basicIsShared.
	self assert: #(2) asArray equals: placed first asArray.
	self
		should: [ other allocateDuring: [ root deepCopy ] ]
		raise: BoundaryViolation
]

{ #category : #'tests - deepCopy' }
SharedCopyTest >> testAClassesOwnDeepCopyMeetsTheTransactionsEffectGate [
	"D180's consequence: a class's own deepCopyInto: (SharedCopyEffectFixture's starts a future)
	runs outside any transaction for an owned object — under an owned region's allocateDuring: too
	—, and inside the walk's one transaction for a shared one, where the future's creation is
	refused before effect (§16.6) and the refusal arrives at the caller as its reconstruction, a
	TransactionEffectError."
	| owned shared |
	owned := SharedCopyEffectFixture new.
	self assert: 42 equals: owned deepCopy answer.
	self assert: 42 equals: (OwnedRegion create allocateDuring: [ SharedCopyEffectFixture new deepCopy ]) answer.
	shared := SharedRegion create allocateDuring: [ SharedCopyEffectFixture new ].
	self should: [ shared deepCopy ] raise: TransactionEffectError.
	self should: [ (Array with: shared) deepCopy ] raise: TransactionEffectError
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
	"A cache, a queue of either kind and a write-once cell refuse copy, a copy having no meaning for
	them (their class comments say why): each class of them defines or inherits a Kernel-Shared
	copy that signals shouldNotImplement's error, the kernel having no class of its own for it.
	deepCopy answers each as itself (D174 (3)). A reference, a storage's control and a region are
	protected runtime objects, which refuse both (§28.2)."
	| facilities |
	facilities := OrderedCollection new.
	facilities
		add: SharedCache new;
		add: SharedQueue new;
		add: (AtomicSharedQueue new: 4);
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
			description: name , ' does not opt out of deepCopy''s reading' ].
	{ SharedStorage size: 1 initial: nil. SharedStorage managedSize: 1 initial: nil. SharedRegion create } do: [ :each |
		self should: [ each copy ] raise: ProtectedObjectError.
		self should: [ each deepCopy ] raise: ProtectedObjectError.
		self assert: { each } deepCopy first == each.
		self deny: each deepCopiesBySnapshot ]
]

{ #category : #support }
SharedCopyTest >> refusalOf: aBlock [
	"The text of the Error aBlock signals, or nil when it signals none."
	aBlock on: Error do: [ :e | ^ e messageText ].
	^ nil
]
