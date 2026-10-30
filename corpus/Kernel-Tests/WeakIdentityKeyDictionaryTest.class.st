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
test, the cleared ones included: none asserts that an entry whose key nothing else holds survives
(A.4 item 2). Slice WS-W2.2 adds the clearing legs — cycles through the values, chains."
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
	self assert: dictionary values sorted equals: #(10 50).
	self assert: dictionary associations class == Array.
	self assert: (dictionary associations includes: a -> 10).
	self assert: dictionary asArray sorted equals: #(10 50).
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
	new Ephemeron; a rehash drops the tombstones and keeps every live entry."
	| chain dictionary slots home indices rehashed |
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
	(1 to: 20) do: [ :index | dictionary at: (WeakElementFixture number: 100 + index) put: index ].
	rehashed := self slotsOf: dictionary.
	self deny: rehashed == slots.
	self assert: (rehashed count: [ :each | each isNil or: [ (each isKindOf: Ephemeron) and: [ each isCleared ] ] ]) equals: 0.
	self assert: (dictionary at: (chain at: 4)) equals: 4.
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
	self assert: dictionary values sorted equals: #(20 40 60 80 100 120).
	self assert: (dictionary associations collect: [ :each | each value ]) sorted equals: #(20 40 60 80 100 120).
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
