"The one walk over the hash tables' slots, HashedCollection class >> slotsOf:do: (slice WS-K100;
the size audit's F25): ascending up to 64 slots, in seven lanes above, every slot once at every
size; every enumeration of every hashed collection in its order — the parallel operations and
their transactional forms too, whose positions are the established enumeration order (§20.2), and
the exporter's description of a failure —; what a block may do to the table it is walked on; and
that a table filled from a SharedDictionary's walk probes no further than one filled from a list.
The steps of every filling are counted by mt-interp's tests/image.rs over HashedFillFixture."
Class {
	#name : #HashedWalkTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #support }
HashedWalkTest >> walkOf: slotCount [
	"The order in which the one walk visits a table of slotCount slots."
	| visited |
	visited := OrderedCollection new.
	HashedCollection slotsOf: (1 to: slotCount) asArray do: [ :each | visited add: each ].
	^ visited asArray
]

{ #category : #support }
HashedWalkTest >> suppliedBy: aCollection [
	"What do: supplies, as an Array."
	| supplied |
	supplied := OrderedCollection new.
	aCollection do: [ :each | supplied add: each ].
	^ supplied asArray
]

{ #category : #support }
HashedWalkTest >> walked: slots [
	"What the slots of a hash table — the first instance variable of each hashed collection —
	hold in the order of the walk, the empty ones left out."
	^ ((self walkOf: slots size) collect: [ :each | slots at: each ]) reject: [ :each | each isNil ]
]

{ #category : #support }
HashedWalkTest >> assert: anArray isTheOrderOf: another [
	"The same objects at the same positions."
	self assert: anArray size equals: another size.
	1 to: anArray size do: [ :index | self assert: (anArray at: index) == (another at: index) ]
]

{ #category : #tests }
HashedWalkTest >> testATableOfUpTo64SlotsIsWalkedInAscendingOrder [
	#(0 1 8 16 63 64) do: [ :size | self assert: (self walkOf: size) equals: (1 to: size) asArray ]
]

{ #category : #tests }
HashedWalkTest >> testALargerTableIsWalkedInSevenLanes [
	"Each slot once whatever the number of slots is modulo seven."
	#(65 66 67 68 69 70 71 128 1000 1024) do: [ :size | | expected walk |
		expected := OrderedCollection new.
		1 to: 7 do: [ :lane | expected addAll: (lane to: size by: 7) ].
		walk := self walkOf: size.
		self assert: walk equals: expected asArray.
		self assert: walk sorted equals: (1 to: size) asArray ]
]

{ #category : #tests }
HashedWalkTest >> testEveryEnumerationOfASetTakesTheWalksOrder [
	#(20 200) do: [ :count |
		{ Set. IdentitySet } do: [ :class | | set order |
			set := class withAll: (1 to: count).
			order := self walked: (set instVarAt: 1).
			self assert: order sorted equals: (1 to: count) asArray.
			self assert: (self suppliedBy: set) equals: order.
			self assert: set asArray equals: order.
			self assert: set asOrderedCollection asArray equals: order.
			self assert: (set inject: '' into: [ :text :each | text, each printString, ' ' ])
				equals: (order inject: '' into: [ :text :each | text, each printString, ' ' ]).
			self assert: (set detect: [ :each | each > 3 ]) equals: (order detect: [ :each | each > 3 ]) ] ]
]

{ #category : #tests }
HashedWalkTest >> testEveryEnumerationOfADictionaryTakesTheWalksOrder [
	#(20 200) do: [ :count |
		{ Dictionary. IdentityDictionary } do: [ :class | | dictionary order var keys values |
			dictionary := class new.
			1 to: count do: [ :each | dictionary at: each put: 0 - each ].
			order := self walked: (dictionary instVarAt: 1).
			self assert: dictionary associations asArray equals: order.
			keys := order collect: [ :each | each key ].
			values := order collect: [ :each | each value ].
			self assert: dictionary keys asArray equals: keys.
			self assert: dictionary values asArray equals: values.
			self assert: (self suppliedBy: dictionary) equals: values.
			keys := OrderedCollection new.
			dictionary keysDo: [ :each | keys add: each ].
			self assert: keys asArray equals: dictionary keys asArray.
			keys := OrderedCollection new.
			dictionary keysAndValuesDo: [ :key :value | keys add: key. self assert: value equals: 0 - key ].
			self assert: keys asArray equals: dictionary keys asArray ] ]
]

{ #category : #tests }
HashedWalkTest >> testABagTakesTheOrderOfItsCounts [
	"A Bag counts in a Dictionary, and supplies each element as often as it was added."
	| bag counts expected |
	bag := Bag new.
	1 to: 200 do: [ :each | bag add: each withOccurrences: each \\ 3 + 1 ].
	counts := bag instVarAt: 1.
	expected := OrderedCollection new.
	(self walked: (counts instVarAt: 1)) do: [ :each | each value timesRepeat: [ expected add: each key ] ].
	self assert: (self suppliedBy: bag) equals: expected asArray
]

{ #category : #tests }
HashedWalkTest >> testTheWeakCollectionsTakeTheWalksOrder [
	"Their tables are walked by the same method; held keeps every element."
	| held set dictionary var slots |
	held := HashedFillFixture objects: 200.
	set := HashedFillFixture add: held to: WeakIdentitySet new.
	slots := set instVarAt: 1.
	self assert: slots size > 64.
	self
		assert: (self suppliedBy: set)
		isTheOrderOf: ((self walkOf: slots size) collect: [ :each | slots at: each ] thenSelect: [ :each | each isKindOf: WeakElementFixture ]).
	dictionary := HashedFillFixture put: held in: WeakIdentityKeyDictionary new.
	slots := dictionary instVarAt: 1.
	self assert: slots size > 64.
	self
		assert: dictionary keys asArray
		isTheOrderOf: (((self walkOf: slots size) collect: [ :each | slots at: each ] thenSelect: [ :each | each isKindOf: Ephemeron ]) collect: [ :each | each key ]).
	self assert: held size equals: 200
]

{ #category : #tests }
HashedWalkTest >> testASharedDictionaryIsWalkedInTheWalksOrder [
	"Its buckets are placed by hash too: a chain's entries together, the buckets in the order of
	the walk, outside a transaction and inside the caller's (§3.3)."
	| shared bucketOf order positions |
	shared := SharedDictionary new: 256.
	HashedFillFixture put: (1 to: 400) in: shared.
	order := shared keys asArray.
	self assert: order sorted equals: (1 to: 400) asArray.
	positions := Array new: 256.
	(self walkOf: 256) doWithIndex: [ :slot :index | positions at: slot put: index ].
	bucketOf := [ :key | positions at: key hash \\ 256 + 1 ].
	2 to: order size do: [ :index |
		self assert: (bucketOf value: (order at: index - 1)) <= (bucketOf value: (order at: index)) ].
	self assert: (Transaction atomic: [ shared keys asArray ]) equals: order
]

{ #category : #tests }
HashedWalkTest >> testParallelOperationsTakeTheirPositionsFromTheWalk [
	"§11.2 establishes the input positions before the first callback, and §20.2 numbers the
	children in the established enumeration order: a mapping's results stand where do: supplied
	their elements, in a transaction as outside it, and a reduction's leaves too."
	| set order var results |
	set := Set withAll: (1 to: 200).
	order := self suppliedBy: set.
	self deny: order = order sorted.
	results := set parallelCollect: [ :each | each * 10 ].
	self assert: results asArray equals: (order collect: [ :each | each * 10 ]).
	results := Transaction atomic: [ (set parallelCollect: [ :each | each * 10 ]) asArray asReadOnlyCopy ].
	self assert: results asArray equals: (order collect: [ :each | each * 10 ]).
	self
		assert: (set parallelReduceFixed: [ :left :right | left * 31 + right \\ 1000003 ] initial: 7)
		equals: (order parallelReduceFixed: [ :left :right | left * 31 + right \\ 1000003 ] initial: 7)
]

{ #category : #tests }
HashedWalkTest >> testAnExportedDescriptionKeepsTheWalksOrder [
	"The encoder reads the slots itself, sending nothing (§19.11.5): in the order do: supplies."
	| set dictionary var described |
	set := Set withAll: (1 to: 200).
	described := (FailureDescription of: (ProjectionFailureFixture report: set)) fieldAt: #report ifAbsent: [ nil ].
	self assert: (described fieldAt: #elements) asArray equals: set asArray.
	dictionary := HashedFillFixture put: (1 to: 200) in: Dictionary new.
	described := (FailureDescription of: (ProjectionFailureFixture report: dictionary)) fieldAt: #report ifAbsent: [ nil ].
	self
		assert: ((described fieldAt: #associations) asArray collect: [ :each | each key ])
		equals: dictionary keys asArray
]

{ #category : #tests }
HashedWalkTest >> testAnExportedDescriptionKeepsTheOrderAboutTheWalksChange [
	"The encoder's own walk against do: at the sizes where the lanes begin, every remainder of
	seven among them, each table three quarters full: no slot left out, the last one included."
	#(64 65 66 67 68 69 70 71 128) do: [ :slots | | set dictionary var described |
		set := Set basicNew setCapacity: slots; yourself.
		dictionary := Dictionary basicNew setCapacity: slots; yourself.
		1 to: slots * 3 // 4 do: [ :each | set add: each * 3. dictionary at: each * 5 put: each ].
		self assert: (set instVarAt: 1) size equals: slots.
		self assert: (dictionary instVarAt: 1) size equals: slots.
		described := (FailureDescription of: (ProjectionFailureFixture report: set)) fieldAt: #report ifAbsent: [ nil ].
		self assert: (described fieldAt: #elements) asArray equals: set asArray.
		described := (FailureDescription of: (ProjectionFailureFixture report: dictionary)) fieldAt: #report ifAbsent: [ nil ].
		self
			assert: ((described fieldAt: #associations) asArray collect: [ :each | each key ])
			equals: dictionary keys asArray ]
]

{ #category : #tests }
HashedWalkTest >> testAWalkGoesOnOverTheTableItBeganOn [
	"What a block adds makes the table grow, a fresh one: the walk supplies every element that was
	there when it began once, and none that was added since the growth."
	| set supplied |
	set := Set withAll: (1 to: 96).
	self assert: (set instVarAt: 1) size equals: 128.
	supplied := OrderedCollection new.
	set do: [ :each |
		supplied isEmpty ifTrue: [ 1001 to: 1200 do: [ :other | set add: other ] ].
		supplied add: each ].
	self assert: (supplied asArray select: [ :each | each <= 96 ]) sorted equals: (1 to: 96) asArray.
	self assert: supplied size < 108 description: 'the first eleven are added before the table grows'.
	self assert: set size equals: 296
]

{ #category : #tests }
HashedWalkTest >> testStoringUnderAPresentKeyMovesNothing [
	| dictionary order supplied |
	dictionary := HashedFillFixture put: (1 to: 200) in: Dictionary new.
	order := dictionary keys asArray.
	supplied := OrderedCollection new.
	dictionary keysAndValuesDo: [ :key :value |
		supplied add: key.
		dictionary at: key put: value + 1 ].
	self assert: supplied asArray equals: order.
	self assert: (order allSatisfy: [ :each | (dictionary at: each) = (each + 1) ])
]

{ #category : #tests }
HashedWalkTest >> testRemovingDuringAWalkEndsAndLeavesAConsistentTable [
	"ADR-010 establishes no enumeration of a collection its block changes: a removal moves the
	entries after it in its run, which the walk may then miss or meet again. It ends, supplies
	nothing removed before it began, and the table answers as after any removal; reject: is the
	way to remove."
	{ 40. 1500 } do: [ :count | | set var visits |
		set := Set withAll: (1 to: count).
		visits := 0.
		set do: [ :each |
			visits := visits + 1.
			each even ifTrue: [ set remove: each ifAbsent: [ nil ] ] ].
		self assert: visits <= (set instVarAt: 1) size.
		self assert: ((1 to: count) allSatisfy: [ :each | each even or: [ set includes: each ] ]).
		self assert: set asArray sorted equals: ((1 to: count) select: [ :each | set includes: each ]) asArray.
		self assert: set size equals: set asArray size ]
]

{ #category : #tests }
HashedWalkTest >> testAWeakTableMovesNothingDuringAWalk [
	"An entry removed or cleared leaves a tombstone where it was (ADR-023 A.7), so each element is
	supplied at most once, never after its removal, and every one that stays exactly once, in
	lanes as ascending."
	| held set visits removed |
	held := HashedFillFixture objects: 300.
	set := HashedFillFixture add: held to: WeakIdentitySet new.
	visits := IdentityDictionary new.
	removed := IdentitySet new.
	set do: [ :each |
		self deny: (removed includes: each) description: 'supplied after its removal'.
		visits at: each put: (visits at: each ifAbsent: [ 0 ]) + 1.
		each number even ifTrue: [
			removed add: (set remove: each).
			each number < 300 ifTrue: [
				removed add: (held at: each number + 1).
				set remove: (held at: each number + 1) ifAbsent: [ nil ] ] ] ].
	self assert: (visits values allSatisfy: [ :each | each = 1 ]).
	self assert: ((self suppliedBy: set) allSatisfy: [ :each | visits includesKey: each ]).
	self assert: ((1 to: 300) allSatisfy: [ :each | each even not or: [ visits includesKey: (held at: each) ] ])
]

{ #category : #tests }
HashedWalkTest >> testASharedDictionaryIsWalkedOverItsSnapshot [
	"The buckets are read in one transaction before the first evaluation, so what the block
	stores or removes changes nothing of the walk, in the caller's transaction either."
	| var shared walk |
	walk := [ | supplied |
		supplied := OrderedCollection new.
		shared keysAndValuesDo: [ :key :value |
			supplied add: key.
			shared removeKey: key ifAbsent: [ nil ].
			shared at: key + 1000 put: value ].
		supplied asArray sorted asReadOnlyCopy ].
	shared := HashedFillFixture put: (1 to: 100) in: (SharedDictionary new: 128).
	self assert: walk value equals: (1 to: 100) asArray.
	self assert: shared keys asArray sorted equals: (1001 to: 1100) asArray.
	shared := HashedFillFixture put: (1 to: 100) in: (SharedDictionary new: 128).
	self assert: (Transaction atomic: [ walk value ]) equals: (1 to: 100) asArray.
	self assert: shared keys asArray sorted equals: (1001 to: 1100) asArray
]

{ #category : #tests }
HashedWalkTest >> testADictionaryFilledFromASharedDictionaryDoesNotCluster [
	"SharedDictionary probes nothing itself, but its walk in the order of the hashes would fill a
	Dictionary from its start: 2458 entries in 4096 buckets, of which 1500 fill 2048 slots just
	short of their growth. The mean distance of an entry from the slot its hash names is below 2
	when the entries come from a list."
	| shared target slots var distance |
	shared := HashedFillFixture put: (1 to: 2458) in: (SharedDictionary new: 4096).
	target := Dictionary new.
	shared keysAndValuesDo: [ :key :value | target size < 1500 ifTrue: [ target at: key put: value ] ].
	slots := target instVarAt: 1.
	self assert: slots size equals: 2048.
	distance := 0.
	slots doWithIndex: [ :each :index |
		each isNil ifFalse: [ distance := distance + (index - 1 - (each key hash \\ 2048) \\ 2048) ] ].
	self assert: distance // 1500 < 4 description: 'the mean distance is ', (distance // 1500) printString
]
