"The derived protocol of the library audit's L1c table on the value branch (slice WS-L1c):
ValueSequence repeats what Collection and SequenceableCollection gained, each derived sequence a
new value of the species — a String's Strings, an Interval's Arrays, a ByteArray's ByteArrays —
and a Symbol's derived sequences Strings, as its species is."
Class {
	#name : #ValueSequenceProtocolTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #tests }
ValueSequenceProtocolTest >> testTestsAndExtremes [
	self assert: 'a' isNotEmpty.
	self assert: #e equals: ('' ifEmpty: [ #e ]).
	self assert: 'ab' equals: ('ab' ifEmpty: [ #e ]).
	self assert: 2 equals: ('ab' ifNotEmpty: [ :s | s size ]).
	self assert: #n equals: ((1 to: 3) ifEmpty: [ #e ] ifNotEmpty: [ #n ]).
	self assert: 2 equals: ('hello' occurrencesOf: $l).
	self assert: ('hello' includesAll: 'leh').
	self assert: ((1 to: 5) includesAny: #(9 5)).
	self assert: $h equals: 'hello' anyOne.
	self should: [ '' anyOne ] raise: Error.
	self assert: $o equals: 'hello' max.
	self assert: $e equals: 'hello' min.
	self assert: 15 equals: (1 to: 5) sum.
	self assert: 0 equals: (1 to: 0) sum.
	self assert: 30 equals: ((1 to: 5) sum: [ :each | each * 2 ]).
	self assert: 6 equals: (#[1 2 3] detectSum: [ :each | each ]).
	self assert: 3 equals: (1 to: 5) average.
	self should: [ (1 to: 0) average ] raise: Error.
	self assert: 120 equals: ((1 to: 5) fold: [ :a :b | a * b ]).
	self assert: 120 equals: ((1 to: 5) reduce: [ :a :b | a * b ]).
	self should: [ '' fold: [ :a :b | a ] ] raise: Error.
	self assert: 'ccc' equals: (#('a' 'ccc') asOrderedCollection detectMax: [ :s | s size ]).
	self assert: $a equals: ('banana' detectMin: [ :c | c value ]).
	self assert: nil equals: ('' detectMax: [ :c | c value ])
]

{ #category : #tests }
ValueSequenceProtocolTest >> testEnumerations [
	| var seen |
	self assert: 'H' equals: ('hello' collect: [ :c | c asUppercase ] thenSelect: [ :c | c = $H ]).
	self assert: 'LL' equals: ('hello' select: [ :c | c = $l ] thenCollect: [ :c | c asUppercase ]).
	self assert: $L equals: ('hello' detect: [ :c | c = $l ] ifFound: [ :c | c asUppercase ]).
	self assert: nil equals: ('hello' detect: [ :c | c = $z ] ifFound: [ :c | c ]).
	self assert: #none equals: ('hello' detect: [ :c | c = $z ] ifFound: [ :c | c ] ifNone: [ #none ]).
	self assert: 'aabb' equals: ('ab' flatCollect: [ :c | String with: c with: c ]).
	self assert: #(1 1 2 2) asArray equals: ((1 to: 2) flatCollect: [ :i | Array with: i with: i ]).
	self assert: #('ab' 1 2) asArray equals: (Array with: 'ab' with: (1 to: 2)) flattened.
	self assert: #($a $b) asArray equals: 'ab' flattened.
	self assert: 'eo' equals: (('hello' groupedBy: [ :c | c isVowel ]) at: true).
	self assert: #(1 3) asArray equals: (((1 to: 4) groupedBy: [ :i | i odd ]) at: true).
	seen := OrderedCollection new.
	'abc' with: #(1 2 3) do: [ :c :i | seen add: i ].
	self assert: #(1 2 3) asArray equals: seen asArray.
	seen := OrderedCollection new.
	'ab' withIndexDo: [ :c :i | seen add: i ].
	self assert: #(1 2) asArray equals: seen asArray.
	seen := OrderedCollection new.
	'abcde' from: 2 to: 3 do: [ :c | seen add: c ].
	self assert: #($b $c) asArray equals: seen asArray.
	seen := OrderedCollection new.
	'abc' from: 2 to: 3 keysAndValuesDo: [ :i :c | seen add: i ].
	self assert: #(2 3) asArray equals: seen asArray.
	seen := OrderedCollection new.
	'abcd' pairsDo: [ :a :b | seen add: (String with: a with: b) ].
	self assert: #('ab' 'cd') asArray equals: seen asArray.
	self assert: 'bdf' equals: ('abc' withIndexCollect: [ :c :i | Character value: c value + i ]).
	self assert: #(2 4) asArray equals: ((1 to: 2) collectWithIndex: [ :each :i | each + i ])
]

{ #category : #tests }
ValueSequenceProtocolTest >> testSetOperations [
	self assert: 'heo' equals: ('hello' difference: 'l').
	self assert: 'lo' equals: ('hello' intersection: 'ol').
	self assert: 'helowrd' equals: ('hello' union: 'world').
	self assert: #(2 3) asArray equals: ((1 to: 3) intersection: #(3 2 9))
]

{ #category : #tests }
ValueSequenceProtocolTest >> testAccess [
	self assert: $b equals: ('abc' at: 2 ifAbsent: [ nil ]).
	self assert: nil equals: ('abc' at: 4 ifAbsent: [ nil ]).
	self assert: $c equals: ('abc' after: $b).
	self assert: $a equals: ('abc' before: $b).
	self should: [ 'abc' after: $c ] raise: Error.
	self should: [ 'abc' before: $z ] raise: Error.
	self assert: 3 equals: ('hello' findFirst: [ :c | c = $l ]).
	self assert: 4 equals: ('hello' findLast: [ :c | c = $l ]).
	self assert: 0 equals: ((1 to: 3) findFirst: [ :i | i > 3 ]).
	self assert: 2 equals: ('abc' indexOf: $b ifAbsent: [ 0 ]).
	self assert: #no equals: ('abc' indexOf: $z ifAbsent: [ #no ]).
	self assert: 3 equals: ('hello' indexOfSubCollection: 'll' startingAt: 1).
	self assert: 0 equals: ('hello' indexOfSubCollection: 'll' startingAt: 4).
	self assert: #no equals: ('hello' indexOfSubCollection: 'xy' startingAt: 1 ifAbsent: [ #no ])
]

{ #category : #tests }
ValueSequenceProtocolTest >> testCopies [
	self assert: 'olleh' equals: 'hello' reverse.
	self assert: 'he' equals: ('hello' first: 2).
	self assert: 'lo' equals: ('hello' last: 2).
	self assert: 'llo' equals: ('hello' allButFirst: 2).
	self assert: 'hel' equals: ('hello' allButLast: 2).
	self assert: 'he' equals: ('hello' copyUpTo: $l).
	self assert: 'lo' equals: ('hello' copyAfter: $l).
	self assert: 'hel' equals: ('hello' copyUpToLast: $l).
	self assert: 'o' equals: ('hello' copyAfterLast: $l).
	self assert: 'heo' equals: ('hello' copyWithout: $l).
	self assert: 'hexxo' equals: ('hello' copyReplaceAll: 'll' with: 'xx').
	self assert: 'hELLo' equals: ('hello' copyReplaceFrom: 2 to: 4 with: 'ELL').
	self assert: 'h**lo' equals: ('hello' copyReplaceFrom: 2 to: 3 withObject: $*).
	self assert: 'he--o' equals: ('hello' copyReplacing: $l withObject: $-).
	self assert: 'he--o' equals: ('hello' copyReplacing: $l with: $-).
	self should: [ 'hello' copyReplaceFrom: 7 to: 6 with: 'x' ] raise: SubscriptOutOfBounds.
	self assert: String equals: (#hello copyReplaceAll: 'l' with: 'L') class.
	self assert: #[1 9 3] equals: (#[1 2 3] copyReplacing: 2 withObject: 9).
	self assert: #(1 2 3) asArray equals: ((1 to: 4) first: 3).
	self assert: Array equals: ((1 to: 4) copyWithout: 2) class
]

{ #category : #tests }
ValueSequenceProtocolTest >> testSortingAndConversions [
	self assert: 'ehllo' equals: 'hello' sorted.
	self assert: 'ollhe' equals: ('hello' sorted: [ :a :b | a >= b ]).
	self assert: #(3 2 1) asArray equals: ((1 to: 3) sorted: [ :a :b | a >= b ]).
	self assert: Bag equals: 'hello' asBag class.
	self assert: #[1 2 3] equals: (1 to: 3) asByteArray.
	self assert: #($e $h $l $l $o) asArray equals: 'hello' asSortedCollection asArray.
	self assert: #(3 2 1) asArray equals: ((1 to: 3) asSortedCollection: [ :a :b | a >= b ]) asArray.
	self assert: 'hello' equals: 'hello' rehash
]

{ #category : #tests }
ValueSequenceProtocolTest >> testIterableContractKeepsBothBranchesAligned [
	"Every selector of the L1c table that Collection or SequenceableCollection answers,
	ValueSequence answers too (the audit's 'and ValueSequence where the sequences lack it')."
	#(#asBag #asByteArray #asSortedCollection #asSortedCollection: #occurrencesOf: #rehash
	#anyOne #sorted #sorted: #ifEmpty: #ifNotEmpty: #ifEmpty:ifNotEmpty: #isNotEmpty #sum #sum:
	#detectSum: #max #min #detectMax: #detectMin: #average #fold: #reduce:
	#collect:thenSelect: #select:thenCollect: #detect:ifFound: #detect:ifFound:ifNone:
	#flatCollect: #flattened #groupedBy: #asDictionary #includesAll: #includesAny:
	#difference: #intersection: #union: #after: #before: #at:ifAbsent: #copyReplaceAll:with:
	#copyReplaceFrom:to:with: #copyReplaceFrom:to:withObject: #copyReplacing:withObject:
	#copyReplacing:with: #copyWithout: #findFirst: #findLast: #from:to:do:
	#from:to:keysAndValuesDo: #indexOf:ifAbsent: #indexOfSubCollection:startingAt:
	#indexOfSubCollection:startingAt:ifAbsent: #reverse #with:do: #withIndexDo:
	#withIndexCollect: #collectWithIndex: #pairsDo: #first: #last: #allButFirst: #allButLast:
	#copyUpTo: #copyAfter: #copyUpToLast: #copyAfterLast:) do: [ :selector |
		self assert: ('abc' respondsTo: selector) description: selector.
		self assert: (#(1) respondsTo: selector) description: selector ]
]
