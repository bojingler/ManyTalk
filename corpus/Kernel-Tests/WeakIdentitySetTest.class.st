"WeakIdentitySet's tests (ADR-023 A, F.2; slice WS-W1.1): the protocol, identity, nil never an
element, add: and withAll: refusing a value of each kind before any change (the owner's decision
D47), identity objects of every kind held, lookups taking any object, the strong snapshots and a
copy weak like the original, growth and removal, and simulated clears — at:put: nil on the set's
WeakArray, which a collection does without a message (A.7) — through every probe path: on one
probe chain of elements whose identity hashes collide (a lookup passing a cleared slot and a
removed one, an insertion reusing the first tombstone, a rehash dropping them) and over a whole
table (the enumerations, size, isEmpty, copy, removal and insertion after clears, every element
cleared). The shell takes a subclass (A.6). None asserts that an element nothing else holds
survives (A.4 item 2) but where M8's runtime holds strongly. Slice WS-W2.1 adds the clearing legs
(B.2, B.3): after RuntimeDiagnostics collectGarbage the elements only the set reached — added by a
helper whose frame has returned — are gone and the held ones kept, the enumerations, size,
isEmpty, the snapshots and a copy answering the live ones; every probe path runs after a real
clear, on one chain and through the whole table; and the strong holds keep what nothing else
reaches inside Transaction atomic: and in a shared region."
Class {
	#name : #WeakIdentitySetTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #support }
WeakIdentitySetTest >> elementsOf: aCollection [
	"What do: supplies, as an Array."
	| supplied |
	supplied := OrderedCollection new.
	aCollection do: [ :each | supplied add: each ].
	^ supplied asArray
]

{ #category : #support }
WeakIdentitySetTest >> slotsOf: aSet [
	"The set's WeakArray, its first instance variable (A.7)."
	| slots |
	slots := aSet instVarAt: 1.
	self assert: slots class == WeakArray.
	^ slots
]

{ #category : #support }
WeakIdentitySetTest >> clear: anElement in: aSet [
	"Simulate a collection clearing anElement's slot (A.7): the slot of the set's WeakArray becomes
	nil, a tombstone, without a message to the set."
	| slots index |
	slots := self slotsOf: aSet.
	index := slots indexOf: anElement.
	self assert: index > 0.
	slots at: index put: nil
]

{ #category : #tests }
WeakIdentitySetTest >> testTheProtocol [
	"new, new:, with:, withAll:, add:, remove:, remove:ifAbsent:, includes:, do:, size, isEmpty,
	removeAll (A.2); adding an element already present changes nothing."
	| a b set |
	a := WeakElementFixture number: 1.
	b := WeakElementFixture number: 2.
	set := WeakIdentitySet new.
	self assert: set isEmpty.
	self assert: set size equals: 0.
	self assert: (set add: a) == a.
	self assert: (set add: a) == a.
	set add: b.
	self assert: set size equals: 2.
	self deny: set isEmpty.
	self assert: set notEmpty.
	self assert: (set includes: a).
	self assert: (set remove: a) == a.
	self deny: (set includes: a).
	self assert: set size equals: 1.
	self assert: (set remove: a ifAbsent: [ #absent ]) equals: #absent.
	self should: [ set remove: a ] raise: Error.
	self assert: (self elementsOf: set) equals: { b }.
	set removeAll.
	self assert: set isEmpty.
	self assert: (WeakIdentitySet new: 100) isEmpty.
	self assert: (WeakIdentitySet withAll: { a. b. a }) size equals: 2.
	self assert: (WeakIdentitySet with: a with: b) size equals: 2.
	self assert: set isCollection.
	self assert: (WeakIdentitySet with: a) printString equals: 'a WeakIdentitySet(a WeakElementFixture(1))'
]

{ #category : #tests }
WeakIdentitySetTest >> testMembersAreDistinctByIdentity [
	"Members are distinct by == and placed by identityHash (A.3): an equal object that is not an
	element is not included, and is an element of its own."
	| one equal set |
	one := OrderedCollection with: 1.
	equal := OrderedCollection with: 1.
	self assert: one = equal.
	set := WeakIdentitySet with: one.
	self deny: (set includes: equal).
	set add: equal.
	self assert: set size equals: 2.
	self assert: (set remove: equal) == equal.
	self assert: (set includes: one)
]

{ #category : #tests }
WeakIdentitySetTest >> testNilIsNeverAnElement [
	"add: nil and withAll: with nil fail before any change, as Set >> add: nil does (A.3); includes:
	nil is false and remove: nil evaluates the block."
	| a set refusal |
	a := WeakElementFixture number: 1.
	set := WeakIdentitySet with: a.
	refusal := [ set add: nil ] on: InvalidArgument do: [ :e | e return: e messageText ].
	self assert: refusal equals: 'nil cannot be an element of a WeakIdentitySet'.
	self should: [ set add: nil ] raise: Error.
	self assert: set size equals: 1.
	self deny: (set includes: nil).
	self assert: (set remove: nil ifAbsent: [ #absent ]) equals: #absent.
	self should: [ WeakIdentitySet withAll: { a. nil } ] raise: InvalidArgument
]

{ #category : #tests }
WeakIdentitySetTest >> testAddAndWithAllRefuseAValue [
	"A value is refused at the store before any change (A.3, the owner's decision D47): add:, with:
	and withAll: with an immediate, true or false, a String, a Symbol, a completed value, a value
	that embeds an identity object — InvalidArgument, the set as it was."
	| a set refusal |
	a := WeakElementFixture number: 1.
	set := WeakIdentitySet with: a.
	WeakElementFixture valuesOfEveryKind do: [ :value |
		self should: [ set add: value ] raise: InvalidArgument.
		self should: [ WeakIdentitySet with: value ] raise: InvalidArgument.
		self should: [ WeakIdentitySet withAll: { a. value } ] raise: InvalidArgument ].
	self assert: set size equals: 1.
	self assert: (self elementsOf: set) equals: { a }.
	refusal := [ set add: 'text' ] on: InvalidArgument do: [ :e | e return: e messageText ].
	self assert: refusal equals: 'WeakIdentitySet refuses a value (an instance of String): a value has no lifetime to end (ADR-023 A.3, D47)'
]

{ #category : #tests }
WeakIdentitySetTest >> testIdentityObjectsOfEveryKindAreElements [
	"Every identity object is an element, whatever its region or kind (A.3)."
	| objects set |
	objects := WeakElementFixture identityObjectsOfEveryKind.
	set := WeakIdentitySet withAll: objects.
	self assert: set size equals: objects size.
	self assert: (objects allSatisfy: [ :each | set includes: each ])
]

{ #category : #tests }
WeakIdentitySetTest >> testLookupsTakeAnyObject [
	"A lookup takes any object and answers as for one never added (D47): includes: a value is
	false, remove: a value evaluates the block, and remove: one signals the not-found Error."
	| a set |
	a := WeakElementFixture number: 1.
	set := WeakIdentitySet with: a.
	WeakElementFixture valuesOfEveryKind do: [ :value |
		self deny: (set includes: value).
		self assert: (set remove: value ifAbsent: [ #absent ]) equals: #absent.
		self should: [ set remove: value ] raise: Error ].
	self assert: set size equals: 1
]

{ #category : #tests }
WeakIdentitySetTest >> testDerivedCollectionsAreStrongSnapshots [
	"collect:, select: and reject: answer IdentitySets, my species, which hold values too; asArray
	an Array, asIdentitySet an IdentitySet; copy alone answers a WeakIdentitySet, weak like the
	original, with a WeakArray of its own (A.4 item 4)."
	| a b set copy |
	a := WeakElementFixture number: 1.
	b := WeakElementFixture number: 5.
	set := WeakIdentitySet with: a with: b.
	self assert: (set collect: [ :each | each number ]) class == IdentitySet.
	self assert: (set collect: [ :each | each number ]) asArray sorted equals: #(1 5) asArray.
	self assert: (set select: [ :each | each number > 3 ]) class == IdentitySet.
	self assert: (set select: [ :each | each number > 3 ]) asArray equals: { b }.
	self assert: (set reject: [ :each | each number > 3 ]) asArray equals: { a }.
	self assert: set asArray class == Array.
	self assert: set asArray sorted equals: { a. b }.
	self assert: set asIdentitySet class == IdentitySet.
	self assert: set asIdentitySet size equals: 2.
	self assert: set species == IdentitySet.
	copy := set copy.
	self assert: copy class == WeakIdentitySet.
	self deny: (self slotsOf: copy) == (self slotsOf: set).
	copy remove: a.
	self assert: (set includes: a).
	self should: [ copy add: 3 ] raise: InvalidArgument
]

{ #category : #tests }
WeakIdentitySetTest >> testGrowthRemovalAndChurn [
	"The table grows past three quarters and rehashes without losing an element; removals leave
	tombstones that lookups pass and insertions reuse; adding and removing over and over keeps the
	capacity bounded by the live elements (A.7)."
	| elements set |
	elements := (1 to: 200) asArray collect: [ :each | WeakElementFixture number: each ].
	set := WeakIdentitySet new.
	elements do: [ :each | set add: each ].
	self assert: set size equals: 200.
	self assert: (elements allSatisfy: [ :each | set includes: each ]).
	elements doWithIndex: [ :each :index | index odd ifTrue: [ set remove: each ] ].
	self assert: set size equals: 100.
	elements doWithIndex: [ :each :index | self assert: (set includes: each) equals: index even ].
	elements do: [ :each | set add: each ].
	self assert: set size equals: 200.
	1 to: 1000 do: [ :index |
		| transient |
		transient := WeakElementFixture number: index.
		set add: transient.
		set remove: transient ].
	self assert: set size equals: 200.
	self assert: (elements allSatisfy: [ :each | set includes: each ]).
	self assert: (self slotsOf: set) size <= 512
]

{ #category : #tests }
WeakIdentitySetTest >> testSimulatedClearsOnOneProbeChain [
	"Four elements whose identity hashes collide modulo the capacity (16 for new: 8) occupy four
	consecutive slots from their home slot (A.7). A simulated clear of the second leaves a tombstone
	that the probes of the third and fourth pass; a removal of the third another; adding the second
	and the third again reuses the first tombstone each probe passed; a rehash drops the
	tombstones and keeps every element. The test holds every element it adds, the twenty that make
	the set grow included: since slice WS-W2.1 a collection clears an element nothing else reaches,
	and under the parallel executor and MANYTALK_GC_STRESS one may fall between two additions."
	| chain set slots home indices extras rehashed |
	chain := WeakElementFixture collidingElements: 4 modulo: 16.
	set := WeakIdentitySet new: 8.
	slots := self slotsOf: set.
	self assert: slots size equals: 16.
	chain do: [ :each | set add: each ].
	home := chain first identityHash \\ 16 + 1.
	indices := #(1 2 3 4) collect: [ :index | home + index - 2 \\ 16 + 1 ].
	chain doWithIndex: [ :each :index | self assert: (slots at: (indices at: index)) == each ].
	slots at: (indices at: 2) put: nil.
	self deny: (set includes: (chain at: 2)).
	self assert: (set includes: (chain at: 3)).
	self assert: (set includes: (chain at: 4)).
	self assert: set size equals: 3.
	self assert: (set remove: (chain at: 3)) == (chain at: 3).
	self assert: (slots at: (indices at: 3)) isNil.
	self assert: (set includes: (chain at: 4)).
	self deny: (set includes: (chain at: 3)).
	self assert: (set remove: (chain at: 2) ifAbsent: [ #absent ]) equals: #absent.
	set add: (chain at: 2).
	self assert: (slots at: (indices at: 2)) == (chain at: 2).
	set add: (chain at: 3).
	self assert: (slots at: (indices at: 3)) == (chain at: 3).
	self assert: set size equals: 4.
	slots at: (indices at: 1) put: nil.
	self assert: ((chain allButFirst) allSatisfy: [ :each | set includes: each ]).
	extras := (101 to: 120) asArray collect: [ :each | WeakElementFixture number: each ].
	extras do: [ :each | set add: each ].
	rehashed := self slotsOf: set.
	self deny: rehashed == slots.
	self assert: (rehashed count: [ :each | each isNil ]) equals: 0.
	self assert: ((chain allButFirst) allSatisfy: [ :each | set includes: each ]).
	self assert: (extras allSatisfy: [ :each | set includes: each ]).
	self deny: (set includes: chain first)
]

{ #category : #tests }
WeakIdentitySetTest >> testSimulatedClearsThroughTheWholeTable [
	"Clears over a whole table (A.7): after half the elements' slots are cleared, lookups pass the
	tombstones, the enumerations, size, isEmpty, asArray and collect: skip them, a removal and an
	insertion work past them, a copy keeps the live elements only, a rehash drops the tombstones,
	and a set whose every element is cleared is empty and takes a new element."
	| elements cleared kept set copy extra |
	elements := (1 to: 12) asArray collect: [ :each | WeakElementFixture number: each ].
	set := WeakIdentitySet withAll: elements.
	cleared := elements select: [ :each | each number odd ].
	kept := elements reject: [ :each | each number odd ].
	cleared do: [ :each | self clear: each in: set ].
	self assert: (kept allSatisfy: [ :each | set includes: each ]).
	self assert: (cleared noneSatisfy: [ :each | set includes: each ]).
	self assert: set size equals: 6.
	self deny: set isEmpty.
	self assert: (self elementsOf: set) sorted equals: kept.
	self assert: set asArray sorted equals: kept.
	self assert: (set collect: [ :each | each number ]) asArray sorted equals: #(2 4 6 8 10 12) asArray.
	self assert: (set detect: [ :each | each number = 4 ]) == (kept at: 2).
	copy := set copy.
	self assert: copy size equals: 6.
	self assert: (kept allSatisfy: [ :each | copy includes: each ]).
	self assert: (cleared noneSatisfy: [ :each | copy includes: each ]).
	self assert: (set remove: kept first) == kept first.
	self assert: set size equals: 5.
	cleared do: [ :each | set add: each ].
	self assert: set size equals: 11.
	self assert: (cleared allSatisfy: [ :each | set includes: each ]).
	self assert: (kept allButFirst allSatisfy: [ :each | set includes: each ]).
	self assert: copy size equals: 6.
	extra := (13 to: 40) asArray collect: [ :each | WeakElementFixture number: each ].
	extra do: [ :each | set add: each ].
	self assert: set size equals: 39.
	self assert: ((self slotsOf: set) count: [ :each | each isNil ]) equals: 0.
	(self elementsOf: set) do: [ :each | self clear: each in: set ].
	self assert: set isEmpty.
	self assert: set size equals: 0.
	self assert: set asArray isEmpty.
	set add: elements first.
	self assert: set size equals: 1.
	self assert: (set includes: elements first)
]

{ #category : #support }
WeakIdentitySetTest >> addTransientsNumbered: numbers to: aSet [
	"Adds to aSet a fresh fixture per number that nothing but aSet reaches once this frame has
	returned (ADR-023 C.5), with candidacy off (WeakArrayTest class >> withoutSpeculation:)."
	WeakArrayTest withoutSpeculation: [ numbers do: [ :each | aSet add: (WeakElementFixture number: each) ] ]
]

{ #category : #support }
WeakIdentitySetTest >> addTransientsNumbered: numbers to: aSet heldBy: anArray [
	"Adds to aSet a fresh fixture per number, which anArray holds at the number's position in
	numbers until the test lets go of it — so that no collection falling between two additions (the
	parallel executor, MANYTALK_GC_STRESS) clears one —, then aSet alone; with candidacy off."
	WeakArrayTest withoutSpeculation: [
		numbers doWithIndex: [ :each :index |
			| element |
			element := WeakElementFixture number: each.
			anArray at: index put: element.
			aSet add: element ] ]
]

{ #category : #support }
WeakIdentitySetTest >> addChain: aCollection keeping: indices to: aSet [
	"Adds the elements of aCollection to aSet and answers those at indices, as an Array; the others
	are reached through aSet alone once this frame has returned."
	aCollection do: [ :each | aSet add: each ].
	^ indices collect: [ :index | aCollection at: index ]
]

{ #category : #support }
WeakIdentitySetTest >> collidingChainIn: aSet keeping: indices [
	"Four fresh elements whose identity hashes collide modulo 16, added to aSet (of capacity 16)
	in order: answers { home index. the kept elements } — the elements at indices, the others
	reached through aSet alone once this frame has returned (ADR-023 A.7)."
	^ WeakArrayTest withoutSpeculation: [
		| chain |
		chain := WeakElementFixture collidingElements: 4 modulo: 16.
		{ chain first identityHash \\ 16 + 1. self addChain: chain keeping: indices to: aSet } ]
]

{ #category : #tests }
WeakIdentitySetTest >> testACollectionClearsTheElementsNothingElseReaches [
	"W2.1 (ADR-023 B.2, B.3; A.4 items 1 to 3): in the test's own region, RuntimeDiagnostics
	collectGarbage clears the elements only the set reached — added by a helper whose frame has
	returned — and keeps every element the test holds; size, isEmpty, do:, includes:, asArray and a
	copy then answer the live elements alone, and the cleared ones never return."
	| kept set copy |
	kept := (1 to: 6) asArray collect: [ :each | WeakElementFixture number: each * 2 ].
	set := WeakIdentitySet withAll: kept.
	self addTransientsNumbered: #(1 3 5 7 9 11) to: set.
	RuntimeDiagnostics collectGarbage.
	self assert: set size equals: 6.
	self deny: set isEmpty.
	self assert: (kept allSatisfy: [ :each | set includes: each ]).
	self assert: (self elementsOf: set) sorted equals: kept.
	self assert: set asArray sorted equals: kept.
	self
		assert: ((self slotsOf: set) asArray reject: [ :each | each isNil or: [ kept includes: each ] ]) asIdentitySet size = 1
		description: 'besides the kept elements and the tombstones, only the empty marker'.
	copy := set copy.
	self assert: copy size equals: 6.
	RuntimeDiagnostics collectGarbage.
	self assert: set size equals: 6.
	self assert: (self elementsOf: copy) sorted equals: kept
]

{ #category : #tests }
WeakIdentitySetTest >> testEveryProbePathRunsAfterARealClearOnOneChain [
	"testSimulatedClearsOnOneProbeChain after a real clear (ADR-023 A.7; slice WS-W2.1): four
	elements whose identity hashes collide modulo 16 occupy four consecutive slots from their home;
	the test keeps the first and the third; a forced collection clears the second and the fourth,
	whose slots become tombstones — nil — that the lookup of the third passes; an insertion reuses
	the first tombstone its probe passed; twenty more elements, held while they are added, make
	the set grow, and its rehash drops the tombstones and keeps every live element; once the test
	lets go of the twenty, the next collection clears them."
	| set slots chain home kept indices added held |
	set := WeakIdentitySet new: 8.
	slots := self slotsOf: set.
	self assert: slots size equals: 16.
	chain := self collidingChainIn: set keeping: #(1 3).
	home := chain at: 1.
	kept := chain at: 2.
	indices := #(1 2 3 4) collect: [ :index | home + index - 2 \\ 16 + 1 ].
	RuntimeDiagnostics collectGarbage.
	self assert: (slots at: (indices at: 1)) == kept first.
	self assert: (slots at: (indices at: 2)) isNil.
	self assert: (slots at: (indices at: 3)) == kept last.
	self assert: (slots at: (indices at: 4)) isNil.
	self assert: set size equals: 2.
	self assert: (set includes: kept last).
	self assert: (set includes: kept first).
	self assert: (set remove: kept first) == kept first.
	self assert: (slots at: (indices at: 1)) isNil.
	self assert: (set includes: kept last).
	set add: kept first.
	self assert: (slots at: (indices at: 1)) == kept first.
	added := WeakElementFixture number: 50.
	set add: added.
	self assert: set size equals: 3.
	self assert: (set includes: added).
	held := Array new: 20.
	self addTransientsNumbered: (101 to: 120) asArray to: set heldBy: held.
	self deny: (self slotsOf: set) == slots description: 'the growth rehashed into a fresh table'.
	self assert: ((self slotsOf: set) count: [ :each | each isNil ]) equals: 0.
	self assert: set size equals: 23.
	1 to: held size do: [ :index | held at: index put: nil ].
	RuntimeDiagnostics collectGarbage.
	self assert: set size equals: 3.
	self assert: ({ kept first. kept last. added } allSatisfy: [ :each | set includes: each ])
]

{ #category : #tests }
WeakIdentitySetTest >> testEveryPathRunsAfterRealClearsThroughTheWholeTable [
	"testSimulatedClearsThroughTheWholeTable after real clears (ADR-023 A.7; slice WS-W2.1): a
	collection clears the half of the elements nothing else reaches; the enumerations, size,
	isEmpty, the snapshots and collect: skip their tombstones, a removal and insertions work past
	them, a copy keeps the live elements only, a growth's rehash drops the tombstones, and once
	every element is dropped and collected the set is empty and takes a new element."
	| kept set copy extra |
	kept := (1 to: 6) asArray collect: [ :each | WeakElementFixture number: each * 2 ].
	set := WeakIdentitySet new.
	kept do: [ :each | set add: each ].
	self addTransientsNumbered: #(1 3 5 7 9 11) to: set.
	RuntimeDiagnostics collectGarbage.
	self assert: (kept allSatisfy: [ :each | set includes: each ]).
	self assert: set size equals: 6.
	self deny: set isEmpty.
	self assert: (set collect: [ :each | each number ]) asArray sorted equals: #(2 4 6 8 10 12) asArray.
	self assert: (set detect: [ :each | each number = 4 ]) == (kept at: 2).
	copy := set copy.
	self assert: copy size equals: 6.
	self assert: (set remove: kept first) == kept first.
	self assert: set size equals: 5.
	set add: kept first.
	self assert: set size equals: 6.
	extra := (13 to: 40) asArray collect: [ :each | WeakElementFixture number: each ].
	extra do: [ :each | set add: each ].
	self assert: set size equals: 34.
	self assert: ((self slotsOf: set) count: [ :each | each isNil ]) equals: 0.
	self assert: copy size equals: 6.
	self assert: (self emptyAfterDroppingEverythingBut: kept first) size equals: 1
]

{ #category : #support }
WeakIdentitySetTest >> emptyAfterDroppingEverythingBut: anElement [
	"A set of fresh elements nothing else reaches is empty after a collection, and takes anElement
	(ADR-023 A.4 item 2): answers it."
	| set |
	set := WeakIdentitySet new.
	self addTransientsNumbered: (1 to: 30) to: set.
	RuntimeDiagnostics collectGarbage.
	self assert: set isEmpty.
	self assert: set size equals: 0.
	self assert: set asArray isEmpty.
	set add: anElement.
	self assert: (set includes: anElement).
	^ set
]

{ #category : #tests }
WeakIdentitySetTest >> testStrongInsideATransactionAndInASharedRegion [
	"C.3 a and C.2 (ADR-023 B.2): an element only the set reaches is kept through a forced
	collection while the set's owner is inside a transaction attempt — and cleared by the first
	collection after the commit —, and kept for good by a set allocated in a shared region."
	| set sizes shared sharedSet |
	set := WeakIdentitySet new.
	sizes := Transaction atomic: [
		self addTransientsNumbered: #(1 2 3) to: set.
		RuntimeDiagnostics collectGarbage.
		set size ].
	self assert: sizes equals: 3.
	RuntimeDiagnostics collectGarbage.
	self assert: set isEmpty.
	shared := SharedRegion create.
	sharedSet := shared allocateDuring: [
		| made |
		made := WeakIdentitySet new.
		self addTransientsNumbered: #(4 5) to: made.
		made ].
	RuntimeDiagnostics collectGarbage.
	self assert: sharedSet size equals: 2
]

{ #category : #tests }
WeakIdentitySetTest >> testTheShellTakesASubclass [
	"WeakIdentitySet is an ordinary collection and may be subclassed (A.6): the run-time definition
	defines a subclass, whose instances have the protocol, the marker and the refusals."
	| class set a refusal |
	class := Behavior primDefine: { #name -> (WeakElementFixture freshClassName: 'W11WeakSet'). #superclass -> #WeakIdentitySet }.
	self assert: class superclass == WeakIdentitySet.
	a := WeakElementFixture number: 1.
	set := class new.
	set add: a.
	self assert: (set includes: a).
	self assert: set size equals: 1.
	refusal := [ set add: 3 ] on: InvalidArgument do: [ :e | e return: e messageText ].
	self assert: (refusal beginsWith: class name , ' refuses a value')
]
