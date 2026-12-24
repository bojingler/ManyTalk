"WeakIdentityKeyDictionary's tests (ADR-023 A, F.2; slice WS-W1.1): the protocol, identity of
the keys, nil never a key, at:put: and at:ifAbsentPut: refusing a value of each kind as a key
before any change — at:ifAbsentPut: before it evaluates its block — (the owner's decision D47),
identity objects of every kind as keys, the values taking any object, lookups taking any object,
the strong snapshots and a copy with ephemerons of its own, growth and removal, and simulated clears
— instVarAt:put: nil on an entry's Ephemeron's key and value part, as a collection clears both
without a message (A.7, C.7) — through every probe path: on one probe chain of keys whose identity
hashes collide (a lookup passing a cleared Ephemeron and a removed entry's nil, an insertion
reusing the first tombstone with a new Ephemeron, a rehash dropping them) and over a whole table
(the enumerations, size, isEmpty, keys, values, associations, collect:, copy, removal and insertion
after clears, every entry cleared). The shell takes a subclass (A.6). Every key is held by the
test in these: none asserts that an entry whose key nothing else holds survives (A.4 item 2) but
where M8's runtime holds strongly. Slice WS-W2.2 adds the clearing legs (B.3, C.5, D.1): after
RuntimeDiagnostics collectGarbage the entries whose keys only the dictionary reached — each value
referring back to its key, which keeps nothing — are gone, their Ephemerons tombstones, and every
held entry kept; every probe path runs after real clears, on one chain and through a whole table,
as the simulated clears' tests run them; a chain of entries, each value holding the next key,
lives as long as its first key; a key's store refuses a value by its header's branch, a value
whose class redefines isValue included (D47); and an owner inside Transaction atomic: and a shared
region hold strongly."
Class {
	#name : #WeakIdentityKeyDictionaryTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #support }
WeakIdentityKeyDictionaryTest >> slotsOf: aDictionary [
	"The dictionary's strong Array of slots, its first instance variable (A.7)."
	| slots |
	slots := aDictionary instVarAt: 1.
	self assert: slots class == Array.
	^ slots
]

{ #category : #support }
WeakIdentityKeyDictionaryTest >> ephemeronOf: aKey in: aDictionary [
	"aKey's Ephemeron among the dictionary's slots."
	^ (self slotsOf: aDictionary) detect: [ :each | (each isKindOf: Ephemeron) and: [ each key == aKey ] ]
]

{ #category : #support }
WeakIdentityKeyDictionaryTest >> clear: aKey in: aDictionary [
	"Simulate a collection clearing aKey's entry (A.7, C.7): the key and the value part of its
	Ephemeron set to nil with instVarAt:put:, without a message to the dictionary."
	| ephemeron |
	ephemeron := self ephemeronOf: aKey in: aDictionary.
	self assert: (ephemeron instVarAt: 1) == aKey.
	ephemeron instVarAt: 1 put: nil; instVarAt: 2 put: nil.
	self assert: ephemeron isCleared
]

{ #category : #support }
WeakIdentityKeyDictionaryTest >> keysOf: aDictionary [
	"The keys keysDo: supplies, sorted by their number."
	| keys |
	keys := OrderedCollection new.
	aDictionary keysDo: [ :each | keys add: each ].
	^ keys asArray sorted
]

{ #category : #tests }
WeakIdentityKeyDictionaryTest >> testTheProtocol [
	"at:put:, at:, at:ifAbsent:, at:ifPresent:, at:ifAbsentPut:, includesKey:, removeKey:,
	removeKey:ifAbsent:, the enumerations, keys, values, associations, size, isEmpty, removeAll,
	add: (A.2); do: and includes: visit the values, as Dictionary's do."
	| a b c dictionary pairs supplied |
	a := WeakElementFixture number: 1.
	b := WeakElementFixture number: 2.
	c := WeakElementFixture number: 3.
	dictionary := WeakIdentityKeyDictionary new.
	self assert: dictionary isEmpty.
	self assert: (dictionary at: a put: 'one') equals: 'one'.
	dictionary at: b put: 2.
	self assert: dictionary size equals: 2.
	self deny: dictionary isEmpty.
	self assert: (dictionary at: a) equals: 'one'.
	self assert: (dictionary at: c ifAbsent: [ #absent ]) equals: #absent.
	self should: [ dictionary at: c ] raise: KeyNotFound.
	self assert: (dictionary at: a ifPresent: [ :value | value size ]) equals: 3.
	self assert: (dictionary at: c ifPresent: [ :value | value size ]) isNil.
	self assert: (dictionary at: c ifAbsentPut: [ 3 ]) equals: 3.
	self assert: (dictionary at: c ifAbsentPut: [ self fail ]) equals: 3.
	self assert: (dictionary includesKey: c).
	self assert: (dictionary at: a put: 'uno') equals: 'uno'.
	self assert: (dictionary at: a) equals: 'uno'.
	self assert: dictionary size equals: 3.
	self assert: (dictionary removeKey: b) equals: 2.
	self deny: (dictionary includesKey: b).
	self assert: (dictionary removeKey: b ifAbsent: [ #absent ]) equals: #absent.
	self should: [ dictionary removeKey: b ] raise: KeyNotFound.
	self assert: dictionary size equals: 2.
	self assert: dictionary keys sorted equals: { a. c }.
	self assert: dictionary values size equals: 2.
	self assert: (dictionary values includes: 'uno').
	self assert: (dictionary values includes: 3).
	pairs := OrderedCollection new.
	dictionary keysAndValuesDo: [ :key :value | pairs add: key -> value ].
	self assert: pairs size equals: 2.
	self assert: (pairs includes: a -> 'uno').
	self assert: (dictionary associations includes: c -> 3).
	self assert: (self keysOf: dictionary) equals: { a. c }.
	supplied := OrderedCollection new.
	dictionary valuesDo: [ :value | supplied add: value ].
	self assert: (supplied includes: 3).
	self assert: (dictionary includes: 3).
	self deny: (dictionary includes: c).
	self assert: (dictionary anySatisfy: [ :value | value = 'uno' ]).
	self assert: ((WeakIdentityKeyDictionary new add: c -> 5; yourself) at: c) equals: 5.
	self should: [ dictionary remove: a ] raise: Error.
	self assert: ((WeakIdentityKeyDictionary new at: a put: 5; yourself) printString includesSubstring: 'a WeakElementFixture(1) -> 5').
	dictionary removeAll.
	self assert: dictionary isEmpty.
	self assert: (WeakIdentityKeyDictionary new: 100) isEmpty
]

{ #category : #tests }
WeakIdentityKeyDictionaryTest >> testKeysAreDistinctByIdentity [
	"Keys are distinct by == and placed by identityHash (A.3): an equal object that is not a key is
	not one, and is a key of its own."
	| one equal dictionary |
	one := OrderedCollection with: 1.
	equal := OrderedCollection with: 1.
	self assert: one = equal.
	dictionary := WeakIdentityKeyDictionary new.
	dictionary at: one put: #one.
	self deny: (dictionary includesKey: equal).
	self assert: (dictionary at: equal ifAbsent: [ #absent ]) equals: #absent.
	dictionary at: equal put: #equal.
	self assert: dictionary size equals: 2.
	self assert: (dictionary at: one) equals: #one.
	self assert: (dictionary at: equal) equals: #equal
]

{ #category : #tests }
WeakIdentityKeyDictionaryTest >> testNilIsNeverAKey [
	"at: nil put: and at: nil ifAbsentPut: fail before any change, the block unevaluated (A.3);
	the lookups answer as for a key never stored."
	| a dictionary refusal |
	a := WeakElementFixture number: 1.
	dictionary := WeakIdentityKeyDictionary new.
	dictionary at: a put: 1.
	refusal := [ dictionary at: nil put: 2 ] on: InvalidArgument do: [ :e | e return: e messageText ].
	self assert: refusal equals: 'nil cannot be a key of a WeakIdentityKeyDictionary'.
	self should: [ dictionary at: nil ifAbsentPut: [ self fail ] ] raise: InvalidArgument.
	self assert: dictionary size equals: 1.
	self deny: (dictionary includesKey: nil).
	self assert: (dictionary at: nil ifAbsent: [ #absent ]) equals: #absent.
	self assert: (dictionary at: nil ifPresent: [ :value | self fail ]) isNil.
	self should: [ dictionary at: nil ] raise: KeyNotFound.
	self assert: (dictionary removeKey: nil ifAbsent: [ #absent ]) equals: #absent
]

{ #category : #tests }
WeakIdentityKeyDictionaryTest >> testStoresRefuseAValueAsAKey [
	"A value is refused as a key before any change (A.3, the owner's decision D47): at:put: and
	at:ifAbsentPut: — before it evaluates its block — with an immediate, true or false, a String, a
	Symbol, a completed value, a value that embeds an identity object; InvalidArgument, the
	dictionary as it was."
	| a dictionary refusal |
	a := WeakElementFixture number: 1.
	dictionary := WeakIdentityKeyDictionary new.
	dictionary at: a put: 1.
	WeakElementFixture valuesOfEveryKind do: [ :value |
		self should: [ dictionary at: value put: 2 ] raise: InvalidArgument.
		self should: [ dictionary at: value ifAbsentPut: [ self fail ] ] raise: InvalidArgument.
		self should: [ dictionary add: value -> 2 ] raise: InvalidArgument ].
	self assert: dictionary size equals: 1.
	self assert: (dictionary at: a) equals: 1.
	refusal := [ dictionary at: #a put: 2 ] on: InvalidArgument do: [ :e | e return: e messageText ].
	self assert: refusal equals: 'WeakIdentityKeyDictionary refuses a value as a key (an instance of Symbol): a value has no lifetime to end (ADR-023 A.3, D47)'
]

{ #category : #tests }
WeakIdentityKeyDictionaryTest >> testIdentityObjectsOfEveryKindAreKeys [
	"Every identity object is a key, whatever its region or kind (A.3)."
	| objects dictionary |
	objects := WeakElementFixture identityObjectsOfEveryKind.
	dictionary := WeakIdentityKeyDictionary new.
	objects doWithIndex: [ :each :index | dictionary at: each put: index ].
	self assert: dictionary size equals: objects size.
	objects doWithIndex: [ :each :index | self assert: (dictionary at: each) equals: index ]
]

{ #category : #tests }
WeakIdentityKeyDictionaryTest >> testTheValuesTakeAnyObject [
	"An entry's value is any object, a value of every kind, nil and the key itself included, held
	while its key lives (A.3, D47): only the keys' position is weak."
	| key objects dictionary |
	key := WeakElementFixture number: 1.
	objects := WeakElementFixture identityObjectsOfEveryKind.
	dictionary := WeakIdentityKeyDictionary new.
	WeakElementFixture valuesOfEveryKind , objects , { nil. key } do: [ :each |
		self assert: (dictionary at: key put: each) == each.
		self assert: (dictionary at: key) == each.
		self assert: (dictionary at: key ifAbsent: [ #absent ]) == each ].
	self assert: dictionary size equals: 1.
	self assert: (dictionary at: (WeakElementFixture number: 2) ifAbsentPut: [ 'made' ]) equals: 'made'
]

{ #category : #tests }
WeakIdentityKeyDictionaryTest >> testLookupsTakeAnyObject [
	"A lookup takes any object and answers as for a key never stored (D47): at:ifAbsent: evaluates
	its block, at:ifPresent: answers nil, includesKey: false, at: and removeKey: signal KeyNotFound,
	removeKey:ifAbsent: evaluates its block."
	| a dictionary |
	a := WeakElementFixture number: 1.
	dictionary := WeakIdentityKeyDictionary new.
	dictionary at: a put: 1.
	WeakElementFixture valuesOfEveryKind do: [ :value |
		self assert: (dictionary at: value ifAbsent: [ #absent ]) equals: #absent.
		self assert: (dictionary at: value ifPresent: [ :found | self fail ]) isNil.
		self deny: (dictionary includesKey: value).
		self should: [ dictionary at: value ] raise: KeyNotFound.
		self should: [ dictionary removeKey: value ] raise: KeyNotFound.
		self assert: (dictionary removeKey: value ifAbsent: [ #absent ]) equals: #absent ].
	self assert: dictionary size equals: 1
]

{ #category : #tests }
WeakIdentityKeyDictionaryTest >> testDerivedCollectionsAreStrongSnapshots [
	"collect:, select: and reject: answer IdentityDictionaries, my species, from each live key to
	its collected or selected value; keys, values, associations and asArray answer Arrays; copy
	alone answers a WeakIdentityKeyDictionary, weak like the original (A.4 item 4)."
	| a b dictionary collected |
	a := WeakElementFixture number: 1.
	b := WeakElementFixture number: 5.
	dictionary := WeakIdentityKeyDictionary new.
	dictionary at: a put: 10; at: b put: 50.
	collected := dictionary collect: [ :value | value + 1 ].
	self assert: collected class == IdentityDictionary.
	self assert: (collected at: a) equals: 11.
	self assert: (collected at: b) equals: 51.
	self assert: (dictionary select: [ :value | value > 20 ]) class == IdentityDictionary.
	self assert: (dictionary select: [ :value | value > 20 ]) keys equals: { b }.
	self assert: (dictionary reject: [ :value | value > 20 ]) keys equals: { a }.
	self assert: dictionary keys class == Array.
	self assert: dictionary keys sorted equals: { a. b }.
	self assert: dictionary values class == Array.
	self assert: dictionary values sorted equals: #(10 50) asArray.
	self assert: dictionary associations class == Array.
	self assert: (dictionary associations includes: a -> 10).
	self assert: dictionary asArray sorted equals: #(10 50) asArray.
	self assert: dictionary species == IdentityDictionary.
	self assert: dictionary copy class == WeakIdentityKeyDictionary
]

{ #category : #tests }
WeakIdentityKeyDictionaryTest >> testACopyHasEphemeronsOfItsOwn [
	"A copy is weak like the original and holds ephemerons of its own (A.4 item 4): a store into
	either never changes the other, and an entry the original's collection cleared is a tombstone in
	a copy made afterwards."
	| a b dictionary copy later |
	a := WeakElementFixture number: 1.
	b := WeakElementFixture number: 2.
	dictionary := WeakIdentityKeyDictionary new.
	dictionary at: a put: 1; at: b put: 2.
	copy := dictionary copy.
	self assert: copy class == WeakIdentityKeyDictionary.
	self deny: (self ephemeronOf: a in: copy) == (self ephemeronOf: a in: dictionary).
	copy at: a put: 10.
	self assert: (dictionary at: a) equals: 1.
	self assert: (copy at: a) equals: 10.
	copy removeKey: b.
	self assert: (dictionary at: b) equals: 2.
	dictionary at: b put: 20.
	self deny: (copy includesKey: b).
	self clear: a in: dictionary.
	later := dictionary copy.
	self deny: (later includesKey: a).
	self assert: later size equals: 1.
	self assert: (later at: b) equals: 20.
	self should: [ later at: 3 put: 3 ] raise: InvalidArgument
]

{ #category : #tests }
WeakIdentityKeyDictionaryTest >> testGrowthRemovalAndChurn [
	"The table grows past three quarters and rehashes without losing an entry; removals leave
	tombstones that lookups pass and insertions reuse; storing and removing over and over keeps the
	capacity bounded by the live entries (A.7)."
	| keys dictionary |
	keys := (1 to: 200) asArray collect: [ :each | WeakElementFixture number: each ].
	dictionary := WeakIdentityKeyDictionary new.
	keys do: [ :each | dictionary at: each put: each number ].
	self assert: dictionary size equals: 200.
	self assert: (keys allSatisfy: [ :each | (dictionary at: each) = each number ]).
	keys doWithIndex: [ :each :index | index odd ifTrue: [ dictionary removeKey: each ] ].
	self assert: dictionary size equals: 100.
	keys doWithIndex: [ :each :index | self assert: (dictionary includesKey: each) equals: index even ].
	keys do: [ :each | dictionary at: each ifAbsentPut: [ each number negated ] ].
	self assert: dictionary size equals: 200.
	self assert: (dictionary at: keys first) equals: -1.
	self assert: (dictionary at: (keys at: 2)) equals: 2.
	1 to: 1000 do: [ :index |
		| transient |
		transient := WeakElementFixture number: index.
		dictionary at: transient put: index.
		dictionary removeKey: transient ].
	self assert: dictionary size equals: 200.
	self assert: (keys allSatisfy: [ :each | dictionary includesKey: each ]).
	self assert: (self slotsOf: dictionary) size <= 512
]

{ #category : #tests }
WeakIdentityKeyDictionaryTest >> testSimulatedClearsOnOneProbeChain [
	"Four keys whose identity hashes collide modulo the capacity (16 for new: 8) occupy four
	consecutive slots from their home slot (A.7). A simulated clear of the second key's Ephemeron
	leaves a tombstone that the lookups of the third and fourth pass; a removal of the third a nil
	one; storing the second and the third again reuses the first tombstone each probe passed, with a
	new Ephemeron; a rehash drops the tombstones and keeps every live entry. The test holds every key
	it stores, the twenty that make the dictionary grow included: since slice WS-W2.2 a collection
	clears an entry whose key nothing else reaches, and under the parallel executor and
	MANYTALK_GC_STRESS one may fall between two stores (as WeakIdentitySetTest's twin since WS-W2.1)."
	| chain dictionary slots home indices extras rehashed |
	chain := WeakElementFixture collidingElements: 4 modulo: 16.
	dictionary := WeakIdentityKeyDictionary new: 8.
	slots := self slotsOf: dictionary.
	self assert: slots size equals: 16.
	chain doWithIndex: [ :each :index | dictionary at: each put: index ].
	home := chain first identityHash \\ 16 + 1.
	indices := #(1 2 3 4) collect: [ :index | home + index - 2 \\ 16 + 1 ].
	chain doWithIndex: [ :each :index | self assert: (slots at: (indices at: index)) key == each ].
	self clear: (chain at: 2) in: dictionary.
	self deny: (dictionary includesKey: (chain at: 2)).
	self assert: (dictionary at: (chain at: 2) ifAbsent: [ #absent ]) equals: #absent.
	self assert: (dictionary at: (chain at: 3)) equals: 3.
	self assert: (dictionary at: (chain at: 4)) equals: 4.
	self assert: dictionary size equals: 3.
	self assert: (dictionary removeKey: (chain at: 3)) equals: 3.
	self assert: (slots at: (indices at: 3)) isNil.
	self assert: (dictionary at: (chain at: 4)) equals: 4.
	self assert: (dictionary removeKey: (chain at: 2) ifAbsent: [ #absent ]) equals: #absent.
	dictionary at: (chain at: 2) put: 22.
	self assert: (slots at: (indices at: 2)) key == (chain at: 2).
	self assert: (slots at: (indices at: 2)) value equals: 22.
	dictionary at: (chain at: 3) put: 33.
	self assert: (slots at: (indices at: 3)) key == (chain at: 3).
	self assert: dictionary size equals: 4.
	self assert: (self keysOf: dictionary) equals: chain asArray sorted.
	self clear: chain first in: dictionary.
	self assert: (chain allButFirst allSatisfy: [ :each | dictionary includesKey: each ]).
	extras := (1 to: 20) asArray collect: [ :index | WeakElementFixture number: 100 + index ].
	extras doWithIndex: [ :each :index | dictionary at: each put: index ].
	rehashed := self slotsOf: dictionary.
	self deny: rehashed == slots.
	self assert: (rehashed count: [ :each | each isNil or: [ (each isKindOf: Ephemeron) and: [ each isCleared ] ] ]) equals: 0.
	self assert: (dictionary at: (chain at: 4)) equals: 4.
	self assert: (extras allSatisfy: [ :each | dictionary includesKey: each ]).
	self deny: (dictionary includesKey: chain first)
]

{ #category : #tests }
WeakIdentityKeyDictionaryTest >> testSimulatedClearsThroughTheWholeTable [
	"Clears over a whole table (A.7): after half the entries' Ephemerons are cleared, lookups pass
	them, the enumerations, size, isEmpty, keys, values, associations and collect: skip them, a
	removal and a store work past them, a copy keeps the live entries only, a rehash drops the
	tombstones, and a dictionary whose every entry is cleared is empty and takes a new one."
	| keys cleared kept dictionary copy extra |
	keys := (1 to: 12) asArray collect: [ :each | WeakElementFixture number: each ].
	dictionary := WeakIdentityKeyDictionary new.
	keys do: [ :each | dictionary at: each put: each number * 10 ].
	cleared := keys select: [ :each | each number odd ].
	kept := keys reject: [ :each | each number odd ].
	cleared do: [ :each | self clear: each in: dictionary ].
	self assert: (kept allSatisfy: [ :each | (dictionary at: each) = (each number * 10) ]).
	self assert: (cleared noneSatisfy: [ :each | dictionary includesKey: each ]).
	self assert: dictionary size equals: 6.
	self deny: dictionary isEmpty.
	self assert: (self keysOf: dictionary) equals: kept.
	self assert: dictionary keys sorted equals: kept.
	self assert: dictionary values sorted equals: #(20 40 60 80 100 120) asArray.
	self assert: (dictionary associations collect: [ :each | each value ]) sorted equals: #(20 40 60 80 100 120) asArray.
	self assert: (dictionary collect: [ :value | value + 1 ]) size equals: 6.
	self assert: (dictionary detect: [ :value | value = 40 ]) equals: 40.
	copy := dictionary copy.
	self assert: copy size equals: 6.
	self assert: (kept allSatisfy: [ :each | copy includesKey: each ]).
	self assert: (cleared noneSatisfy: [ :each | copy includesKey: each ]).
	self assert: (dictionary removeKey: kept first) equals: 20.
	self assert: dictionary size equals: 5.
	cleared do: [ :each | dictionary at: each put: each number ].
	self assert: dictionary size equals: 11.
	self assert: (cleared allSatisfy: [ :each | (dictionary at: each) = each number ]).
	self assert: (kept allButFirst allSatisfy: [ :each | dictionary includesKey: each ]).
	self assert: copy size equals: 6.
	extra := (13 to: 40) asArray collect: [ :each | WeakElementFixture number: each ].
	extra do: [ :each | dictionary at: each put: each number ].
	self assert: dictionary size equals: 39.
	self assert: ((self slotsOf: dictionary) count: [ :each | each isNil ]) equals: 0.
	(self keysOf: dictionary) do: [ :each | self clear: each in: dictionary ].
	self assert: dictionary isEmpty.
	self assert: dictionary size equals: 0.
	self assert: dictionary keys isEmpty.
	self assert: dictionary values isEmpty.
	dictionary at: keys first put: #again.
	self assert: dictionary size equals: 1.
	self assert: (dictionary at: keys first) equals: #again
]

{ #category : #tests }
WeakIdentityKeyDictionaryTest >> testTheShellTakesASubclass [
	"WeakIdentityKeyDictionary is an ordinary collection and may be subclassed (A.6): the run-time
	definition defines a subclass, whose instances have the protocol, the marker and the refusals."
	| class dictionary a refusal |
	class := Behavior primDefine: { #name -> (WeakElementFixture freshClassName: 'W11WeakTable'). #superclass -> #WeakIdentityKeyDictionary }.
	self assert: class superclass == WeakIdentityKeyDictionary.
	a := WeakElementFixture number: 1.
	dictionary := class new.
	dictionary at: a put: #one.
	self assert: (dictionary at: a) equals: #one.
	self assert: dictionary size equals: 1.
	refusal := [ dictionary at: 3 put: 4 ] on: InvalidArgument do: [ :e | e return: e messageText ].
	self assert: (refusal beginsWith: class name , ' refuses a value as a key')
]

{ #category : #support }
WeakIdentityKeyDictionaryTest >> putTransientsNumbered: numbers in: aDictionary [
	"Stores under a fresh fixture per number a value that refers back to it, { key. number }, so
	that nothing but aDictionary's Ephemerons reaches the key once this frame has returned (ADR-023
	C.5, D.1: a value part does not keep its own key); with candidacy off (WeakArrayTest class >>
	withoutSpeculation:)."
	WeakArrayTest withoutSpeculation: [
		numbers do: [ :each |
			| key |
			key := WeakElementFixture number: each.
			aDictionary at: key put: (Array with: key with: each) ] ]
]

{ #category : #support }
WeakIdentityKeyDictionaryTest >> putTransientsNumbered: numbers in: aDictionary heldBy: anArray [
	"As putTransientsNumbered:in:, anArray holding each key at its number's position until the test
	lets go of it — so that no collection falling between two stores (the parallel executor,
	MANYTALK_GC_STRESS) clears one —, then aDictionary alone; with candidacy off."
	WeakArrayTest withoutSpeculation: [
		numbers doWithIndex: [ :each :index |
			| key |
			key := WeakElementFixture number: each.
			anArray at: index put: key.
			aDictionary at: key put: (Array with: key with: each) ] ]
]

{ #category : #support }
WeakIdentityKeyDictionaryTest >> collidingChainIn: aDictionary keeping: indices [
	"Four fresh keys whose identity hashes collide modulo 16, stored in aDictionary (of capacity 16)
	in order, each with its position as the value: answers { home index. the kept keys } — the keys
	at indices, the others reached through aDictionary alone once this frame has returned (ADR-023
	A.7)."
	^ WeakArrayTest withoutSpeculation: [
		| chain |
		chain := WeakElementFixture collidingElements: 4 modulo: 16.
		chain doWithIndex: [ :each :index | aDictionary at: each put: index ].
		{ chain first identityHash \\ 16 + 1. indices collect: [ :index | chain at: index ] } ]
]

{ #category : #support }
WeakIdentityKeyDictionaryTest >> chainOf: count in: aDictionary from: aHolder [
	"count entries in a chain: the first entry's key is the fixture slot 1 of aHolder holds, each
	entry's value { the next entry's key. its own key }, the next key a fresh fixture that only that
	value reaches once this frame has returned (ADR-023 D.1); with candidacy off."
	WeakArrayTest withoutSpeculation: [
		(1 to: count)
			inject: (aHolder at: 1)
			into: [ :key :index |
				| next |
				next := WeakElementFixture number: 100 + index.
				aDictionary at: key put: (Array with: next with: key).
				next ] ]
]

{ #category : #support }
WeakIdentityKeyDictionaryTest >> clearedOrRemovedIn: aDictionary [
	"How many of aDictionary's slots are tombstones: nil, or a cleared Ephemeron (ADR-023 A.7)."
	^ (self slotsOf: aDictionary) count: [ :each | each isNil or: [ (each isKindOf: Ephemeron) and: [ each isCleared ] ] ]
]

{ #category : #tests }
WeakIdentityKeyDictionaryTest >> testACollectionClearsTheEntriesWhoseKeysNothingElseReaches [
	"W2.2 (ADR-023 B.3, D.1; A.4 items 1 to 3): in the test's own region RuntimeDiagnostics
	collectGarbage clears the entries whose keys only the dictionary reached — stored by a helper,
	held while they are stored and then let go of, each value referring back to its key, which keeps
	nothing —, their Ephemerons cleared into tombstones; every entry whose key the test holds keeps
	its key and its value; size, isEmpty, the enumerations, keys, values and a copy then answer the
	live entries alone, and the cleared ones never return."
	| kept dictionary held copy |
	kept := (1 to: 6) asArray collect: [ :each | WeakElementFixture number: each * 2 ].
	dictionary := WeakIdentityKeyDictionary new.
	kept do: [ :each | dictionary at: each put: (Array with: each with: each number) ].
	held := Array new: 6.
	self putTransientsNumbered: #(1 3 5 7 9 11) in: dictionary heldBy: held.
	self assert: dictionary size equals: 12.
	1 to: held size do: [ :index | held at: index put: nil ].
	RuntimeDiagnostics collectGarbage.
	self assert: dictionary size equals: 6.
	self deny: dictionary isEmpty.
	self assert: (kept allSatisfy: [ :each | (dictionary at: each) first == each ]).
	self assert: (self keysOf: dictionary) equals: kept.
	self assert: dictionary keys sorted equals: kept.
	self assert: (dictionary values collect: [ :each | each last ]) sorted equals: #(2 4 6 8 10 12) asArray.
	self assert: (self clearedOrRemovedIn: dictionary) equals: 6.
	copy := dictionary copy.
	self assert: copy size equals: 6.
	self assert: (self clearedOrRemovedIn: copy) = 6 description: 'the copy''s tombstones are nil'.
	RuntimeDiagnostics collectGarbage.
	self assert: dictionary size equals: 6.
	self assert: (self keysOf: copy) equals: kept
]

{ #category : #tests }
WeakIdentityKeyDictionaryTest >> testEveryProbePathRunsAfterARealClearOnOneChain [
	"testSimulatedClearsOnOneProbeChain after a real clear (ADR-023 A.7; slice WS-W2.2): four keys
	whose identity hashes collide modulo 16 occupy four consecutive slots from their home; the test
	keeps the first and the third; a forced collection clears the second's and the fourth's
	Ephemerons, tombstones that the lookup of the third passes; a removal leaves a nil one, and a
	store reuses the first tombstone its probe passed with a new Ephemeron; twenty more keys, held
	while they are stored, make the dictionary grow, and its rehash drops the tombstones and keeps
	every live entry; once the test lets go of the twenty, the next collection clears them."
	| dictionary slots chain home kept indices added held |
	dictionary := WeakIdentityKeyDictionary new: 8.
	slots := self slotsOf: dictionary.
	self assert: slots size equals: 16.
	chain := self collidingChainIn: dictionary keeping: #(1 3).
	home := chain at: 1.
	kept := chain at: 2.
	indices := #(1 2 3 4) collect: [ :index | home + index - 2 \\ 16 + 1 ].
	RuntimeDiagnostics collectGarbage.
	self assert: (slots at: (indices at: 1)) key == kept first.
	self assert: (slots at: (indices at: 2)) isCleared.
	self assert: (slots at: (indices at: 3)) key == kept last.
	self assert: (slots at: (indices at: 4)) isCleared.
	self assert: dictionary size equals: 2.
	self assert: (dictionary at: kept last) equals: 3.
	self assert: (dictionary at: kept first) equals: 1.
	self assert: (dictionary removeKey: kept first) equals: 1.
	self assert: (slots at: (indices at: 1)) isNil.
	self assert: (dictionary at: kept last) equals: 3.
	dictionary at: kept first put: 11.
	self assert: (slots at: (indices at: 1)) key == kept first.
	self assert: (slots at: (indices at: 1)) value equals: 11.
	added := WeakElementFixture number: 50.
	dictionary at: added put: 50.
	self assert: dictionary size equals: 3.
	held := Array new: 20.
	self putTransientsNumbered: (101 to: 120) asArray in: dictionary heldBy: held.
	self deny: (self slotsOf: dictionary) == slots description: 'the growth rehashed into a fresh table'.
	self assert: (self clearedOrRemovedIn: dictionary) equals: 0.
	self assert: dictionary size equals: 23.
	1 to: held size do: [ :index | held at: index put: nil ].
	RuntimeDiagnostics collectGarbage.
	self assert: dictionary size equals: 3.
	self assert: ({ kept first. kept last. added } allSatisfy: [ :each | dictionary includesKey: each ]).
	self assert: (dictionary at: kept first) equals: 11
]

{ #category : #tests }
WeakIdentityKeyDictionaryTest >> testEveryPathRunsAfterRealClearsThroughTheWholeTable [
	"testSimulatedClearsThroughTheWholeTable after real clears (ADR-023 A.7; slice WS-W2.2): a
	collection clears the half of the entries whose keys nothing else reaches; the lookups, the
	enumerations, size, isEmpty, keys, values, associations and collect: skip them, a removal and
	stores work past them, a copy keeps the live entries only, a growth's rehash drops the
	tombstones, and once every key is let go of and collected the dictionary is empty and takes a
	new entry."
	| kept dictionary copy extra |
	kept := (1 to: 6) asArray collect: [ :each | WeakElementFixture number: each * 2 ].
	dictionary := WeakIdentityKeyDictionary new.
	kept do: [ :each | dictionary at: each put: each number * 10 ].
	self putTransientsNumbered: #(1 3 5 7 9 11) in: dictionary.
	RuntimeDiagnostics collectGarbage.
	self assert: (kept allSatisfy: [ :each | (dictionary at: each) = (each number * 10) ]).
	self assert: dictionary size equals: 6.
	self deny: dictionary isEmpty.
	self assert: (self keysOf: dictionary) equals: kept.
	self assert: dictionary values sorted equals: #(20 40 60 80 100 120) asArray.
	self assert: (dictionary associations collect: [ :each | each value ]) sorted equals: #(20 40 60 80 100 120) asArray.
	self assert: (dictionary collect: [ :value | value + 1 ]) size equals: 6.
	copy := dictionary copy.
	self assert: copy size equals: 6.
	self assert: (dictionary removeKey: kept first) equals: 20.
	self assert: dictionary size equals: 5.
	dictionary at: kept first put: 21.
	self assert: dictionary size equals: 6.
	extra := (13 to: 40) asArray collect: [ :each | WeakElementFixture number: each ].
	extra do: [ :each | dictionary at: each put: each number ].
	self assert: dictionary size equals: 34.
	self assert: (self clearedOrRemovedIn: dictionary) equals: 0.
	self assert: copy size equals: 6.
	self assert: ((self emptyAfterDroppingEverythingBut: kept first) at: kept first) equals: #again
]

{ #category : #support }
WeakIdentityKeyDictionaryTest >> emptyAfterDroppingEverythingBut: aKey [
	"A dictionary of entries whose keys nothing else reaches is empty after a collection, and takes
	an entry under aKey (ADR-023 A.4 item 2): answers it."
	| dictionary |
	dictionary := WeakIdentityKeyDictionary new.
	self putTransientsNumbered: (1 to: 30) in: dictionary.
	RuntimeDiagnostics collectGarbage.
	self assert: dictionary isEmpty.
	self assert: dictionary size equals: 0.
	self assert: dictionary keys isEmpty.
	self assert: dictionary values isEmpty.
	dictionary at: aKey put: #again.
	self assert: (dictionary includesKey: aKey).
	^ dictionary
]

{ #category : #tests }
WeakIdentityKeyDictionaryTest >> testAnEntryWhoseKeyOnlyAnotherEntrysValueReachesLivesWithIt [
	"ADR-023 D.1 through the dictionary: in a chain of entries — each entry's value holding the next
	entry's key and its own key — every entry is kept while the test holds the first key, however
	the copy meets them, and all go together once it lets go of it: a value that refers back to its
	own key keeps nothing."
	| holder dictionary |
	holder := Array with: (WeakElementFixture number: 1).
	dictionary := WeakIdentityKeyDictionary new.
	self chainOf: 5 in: dictionary from: holder.
	RuntimeDiagnostics collectGarbage.
	self assert: dictionary size equals: 5.
	self assert: ((dictionary at: (holder at: 1)) at: 2) == (holder at: 1).
	RuntimeDiagnostics collectGarbage.
	self assert: dictionary size equals: 5.
	holder at: 1 put: nil.
	RuntimeDiagnostics collectGarbage.
	self assert: dictionary isEmpty.
	self assert: (self clearedOrRemovedIn: dictionary) equals: 5
]

{ #category : #tests }
WeakIdentityKeyDictionaryTest >> testAKeysStoreRefusesAValueByItsBranch [
	"D47 in the runtime (slice WS-W2.2): a value whose class redefines isValue passes the
	dictionary's own test but not the store of its new Ephemeron's key, whose primitive decides by
	the header's branch — at:put:, at:ifAbsentPut: and add: refuse it with InvalidArgument, the
	dictionary unchanged; a lookup answers as for a key never stored."
	| key dictionary disguised |
	key := WeakElementFixture number: 1.
	dictionary := WeakIdentityKeyDictionary new.
	dictionary at: key put: #one.
	disguised := WeakDisguisedValue number: 5.
	self deny: disguised isValue.
	self should: [ dictionary at: disguised put: 1 ] raise: InvalidArgument.
	self should: [ dictionary at: disguised ifAbsentPut: [ 1 ] ] raise: InvalidArgument.
	self should: [ dictionary add: disguised -> 1 ] raise: InvalidArgument.
	self assert: dictionary size equals: 1.
	self assert: (dictionary at: key) equals: #one.
	self deny: (dictionary includesKey: disguised).
	self assert: (dictionary at: disguised ifAbsent: [ #absent ]) equals: #absent
]

{ #category : #tests }
WeakIdentityKeyDictionaryTest >> testStrongInsideATransactionAndInASharedRegion [
	"C.3 a and C.2 (ADR-023 B.2, D.1): an entry whose key only the dictionary reaches is kept through
	a forced collection while the dictionary's owner is inside a transaction attempt — and cleared
	by the first collection after the commit —, and kept for good by a dictionary allocated in a
	shared region."
	| dictionary sizes shared sharedDictionary |
	dictionary := WeakIdentityKeyDictionary new.
	sizes := Transaction atomic: [
		self putTransientsNumbered: #(1 2 3) in: dictionary.
		RuntimeDiagnostics collectGarbage.
		dictionary size ].
	self assert: sizes equals: 3.
	RuntimeDiagnostics collectGarbage.
	self assert: dictionary isEmpty.
	shared := SharedRegion create.
	sharedDictionary := shared allocateDuring: [
		| made |
		made := WeakIdentityKeyDictionary new.
		self putTransientsNumbered: #(4 5) in: made.
		made ].
	RuntimeDiagnostics collectGarbage.
	self assert: sharedDictionary size equals: 2
]

{ #category : #tests }
WeakIdentityKeyDictionaryTest >> testTheDerivedOperationsWorkOnTheValues [
	"Slice WS-L1c: as Dictionary's, flatCollect:, groupedBy: and union: work on a strong snapshot
	of the live values and answer Arrays; intersection: filters the live entries into an
	IdentityDictionary, as select: does; asDictionary answers an IdentityDictionary of the live
	entries."
	| a b dictionary common snapshot |
	a := WeakElementFixture number: 1.
	b := WeakElementFixture number: 2.
	dictionary := WeakIdentityKeyDictionary new.
	dictionary at: a put: 10; at: b put: 20.
	self assert: #(10 20 30) asArray equals: (dictionary union: #(30 10)) sorted.
	common := dictionary intersection: #(20 40).
	self assert: IdentityDictionary equals: common class.
	self assert: 1 equals: common size.
	self assert: 20 equals: (common at: b).
	self assert: #(10 11 20 21) asArray equals: (dictionary flatCollect: [ :each | Array with: each with: each + 1 ]) sorted.
	self assert: #(10 20) asArray equals: ((dictionary groupedBy: [ :each | each > 5 ]) at: true) sorted.
	snapshot := dictionary asDictionary.
	self assert: IdentityDictionary equals: snapshot class.
	self assert: 20 equals: (snapshot at: b)
]
