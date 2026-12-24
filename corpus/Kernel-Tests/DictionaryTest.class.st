"Dictionary beyond the Iterable contract (DictionaryIterableTest): the library audit's L1c
fixes and selectors (slice WS-L1c) — addAll: and withAll: of a dictionary (section 6, item 5),
collect: answering a dictionary with the same keys (D174 (5)), keyAtValue:, removeAllKeys:,
at:ifPresent:ifAbsent:, keysSortedSafely, keysAndValuesRemove:, newFrom: and asDictionary, and
the derived operations that work on the values (flatCollect:, groupedBy:, union:) or filter
the entries by them (intersection:, difference:)."
Class {
	#name : #DictionaryTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #private }
DictionaryTest >> abc [
	^ Dictionary new at: #a put: 1; at: #b put: 2; at: #c put: 3; yourself
]

{ #category : #tests }
DictionaryTest >> testAddAllOfADictionary [
	| dictionary other |
	dictionary := Dictionary new at: #a put: 0; at: #z put: 26; yourself.
	other := self abc.
	self assert: other equals: (dictionary addAll: other).
	self assert: 4 equals: dictionary size.
	self assert: 1 equals: (dictionary at: #a).
	self assert: 26 equals: (dictionary at: #z).
	self assert: 3 equals: other size
]

{ #category : #tests }
DictionaryTest >> testAddAllOfAssociations [
	| dictionary |
	dictionary := Dictionary new.
	dictionary addAll: (Array with: #x -> 1 with: #y -> 2).
	self assert: 2 equals: (dictionary at: #y)
]

{ #category : #tests }
DictionaryTest >> testWithAllAndNewFrom [
	| copy |
	copy := Dictionary withAll: self abc.
	self assert: Dictionary equals: copy class.
	self assert: self abc equals: copy.
	self assert: self abc equals: (Dictionary newFrom: self abc).
	self assert: 1 equals: ((Dictionary withAll: (Array with: #k -> 1)) at: #k).
	self assert: IdentityDictionary equals: (IdentityDictionary withAll: self abc) class
]

{ #category : #tests }
DictionaryTest >> testCollectAnswersADictionaryWithTheSameKeys [
	"D174 (5): ANSI's and Pharo's collect:; values collect: answers the values' collection."
	| collected |
	collected := self abc collect: [ :each | each * 10 ].
	self assert: Dictionary equals: collected class.
	self assert: (Dictionary new at: #a put: 10; at: #b put: 20; at: #c put: 30; yourself) equals: collected.
	self assert: #(10 20 30) asArray equals: (self abc values collect: [ :each | each * 10 ]) asArray sorted.
	self assert: IdentityDictionary equals: ((IdentityDictionary new at: #k put: 1; yourself) collect: [ :each | each ]) class
]

{ #category : #tests }
DictionaryTest >> testKeyAtValue [
	self assert: #b equals: (self abc keyAtValue: 2).
	self assert: nil equals: (self abc keyAtValue: 9).
	self assert: #none equals: (self abc keyAtValue: 9 ifAbsent: [ #none ])
]

{ #category : #tests }
DictionaryTest >> testRemoveAllKeys [
	| var dictionary absent |
	dictionary := self abc.
	dictionary removeAllKeys: #(#a #c).
	self assert: #(#b) asArray equals: dictionary keys asArray.
	self should: [ dictionary removeAllKeys: #(#b #q) ] raise: KeyNotFound.
	self assert: 0 equals: dictionary size.
	dictionary := self abc.
	absent := OrderedCollection new.
	dictionary removeAllKeys: #(#a #q #r) ifAbsent: [ absent add: #missing ].
	self assert: 2 equals: absent size.
	self assert: 2 equals: dictionary size
]

{ #category : #tests }
DictionaryTest >> testAtIfPresentIfAbsent [
	self assert: 20 equals: (self abc at: #b ifPresent: [ :value | value * 10 ] ifAbsent: [ 0 ]).
	self assert: 0 equals: (self abc at: #q ifPresent: [ :value | value * 10 ] ifAbsent: [ 0 ])
]

{ #category : #tests }
DictionaryTest >> testKeysSortedSafely [
	| dictionary |
	self assert: #(#a #b #c) asArray equals: self abc keysSortedSafely.
	dictionary := Dictionary new.
	dictionary at: 3 put: nil; at: 'b' put: nil; at: 1 put: nil; at: 'a' put: nil; at: $x put: nil.
	"Classes by name first: Character < SmallInteger < String; then within a class."
	self assert: (Array with: $x with: 1 with: 3 with: 'a' with: 'b') equals: dictionary keysSortedSafely
]

{ #category : #tests }
DictionaryTest >> testKeysAndValuesRemove [
	| dictionary |
	dictionary := self abc.
	dictionary keysAndValuesRemove: [ :key :value | key = #a or: [ value = 3 ] ].
	self assert: #(#b) asArray equals: dictionary keys asArray
]

{ #category : #tests }
DictionaryTest >> testAsDictionaryAndGrouping [
	| dictionary |
	dictionary := self abc.
	self assert: dictionary == dictionary asDictionary.
	self assert: 2 equals: ((Array with: #a -> 1 with: #b -> 2) asDictionary at: #b).
	self assert: #(10 20 30) asArray equals: (dictionary flatCollect: [ :each | Array with: each * 10 ]) asArray sorted.
	self assert: #(1 3) asArray equals: ((dictionary groupedBy: [ :each | each odd ]) at: true) asArray sorted
]

{ #category : #tests }
DictionaryTest >> testSetOperationsWorkOnTheValues [
	"As flatCollect: and groupedBy:, union: answers an Array of values (a dictionary of them would
	have no keys for the argument's elements); intersection: and difference: filter the entries by
	their values, keeping their keys, as select: and reject: do."
	| union common |
	union := self abc union: #(3 4).
	self assert: Array equals: union class.
	self assert: #(1 2 3 4) asArray equals: union sorted.
	common := self abc intersection: #(3 2 9).
	self assert: Dictionary equals: common class.
	self assert: #(#b #c) asArray equals: common keys asArray sorted.
	self assert: 3 equals: (common at: #c).
	self assert: (self abc intersection: #()) isEmpty.
	self assert: #(#a) asArray equals: (self abc difference: #(2 3)) keys asArray.
	self assert: #(1 2 3 9) asArray equals: ((IdentityDictionary new at: #x put: 9; yourself) union: self abc values) sorted
]
