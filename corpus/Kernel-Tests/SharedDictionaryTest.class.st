"SharedDictionary (ADR-011 H.2; ADR-019 H.3): the dictionary over shared cells. The dictionary
protocol under the familiar names (at:, at:put:, at:ifAbsent:, at:ifAbsentPut:, removeKey:, keys,
size, includesKey:), collisions inside one bucket (a dictionary of one bucket chains every entry),
the boundary rule on keys and values, readers in other processes through the read-only reference
(reads work, a write fails with OwnershipError), the Iterable protocol over the values and the
owned results of select: and collect:. Since M5 (WS-C6.1, corpus/README.md's row M5–M6) every
update is a transaction: several writers in futures, colliding in the same buckets, lose no write
and keep the count exact; readers comparing the count with the chains inside a transaction never
find them apart; racing at:ifAbsentPut: binds one value; updates inside the caller's transaction
commit together or not at all."
Class {
	#name : #SharedDictionaryTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #tests }
SharedDictionaryTest >> testStoresLooksUpReplacesAndRemoves [
	| dictionary |
	dictionary := SharedDictionary new.
	self assert: dictionary isEmpty.
	dictionary at: #a put: 1.
	dictionary at: 'b' put: 2.
	dictionary at: 3 put: #three.
	self assert: 3 equals: dictionary size.
	self assert: 1 equals: (dictionary at: #a).
	self assert: 2 equals: (dictionary at: 'b').
	self assert: #three equals: (dictionary at: 3).
	self assert: 10 equals: (dictionary at: #a put: 10).
	self assert: 10 equals: (dictionary at: #a).
	self assert: 3 equals: dictionary size.
	self assert: #none equals: (dictionary at: #missing ifAbsent: [ #none ]).
	self should: [ dictionary at: #missing ] raise: KeyNotFound.
	self assert: (dictionary includesKey: 'b').
	self deny: (dictionary includesKey: #missing).
	self assert: 2 equals: (dictionary removeKey: 'b').
	self deny: (dictionary includesKey: 'b').
	self assert: 2 equals: dictionary size.
	self should: [ dictionary removeKey: 'b' ] raise: KeyNotFound.
	self assert: #gone equals: (dictionary removeKey: 'b' ifAbsent: [ #gone ]).
	self assert: 5 equals: (dictionary at: #e ifAbsentPut: [ 5 ]).
	self assert: 5 equals: (dictionary at: #e ifAbsentPut: [ 6 ]).
	self assert: 11 equals: (dictionary at: #a ifPresent: [ :value | value + 1 ]).
	self assert: (dictionary at: #missing ifPresent: [ :value | value ]) isNil
]

{ #category : #tests }
SharedDictionaryTest >> testOneBucketChainsEveryEntry [
	"Collisions never probe across cells: a one-bucket dictionary keeps every entry in one
	chain, and removal from the middle of the chain keeps the others."
	| dictionary |
	dictionary := SharedDictionary new: 1.
	1 to: 5 do: [ :i | dictionary at: i put: i * i ].
	self assert: 5 equals: dictionary size.
	self assert: #(1 2 3 4 5) asArray equals: dictionary keys sorted.
	dictionary removeKey: 3.
	self assert: #(1 2 4 5) asArray equals: dictionary keys sorted.
	self assert: 16 equals: (dictionary at: 4).
	dictionary at: 4 put: 40.
	self assert: #(1 4 25 40) asArray equals: dictionary values sorted.
	dictionary removeKey: 1; removeKey: 2; removeKey: 4; removeKey: 5.
	self assert: dictionary isEmpty.
	self assert: (dictionary reference at: 1) isNil
]

{ #category : #tests }
SharedDictionaryTest >> testOwnedKeysAndValuesAreRejectedBeforeAnyCellChanges [
	"The chain is validated for repeated sharing before the bucket is written (F-34.3-017): a
	process-owned value, or key, leaves the dictionary unchanged."
	| dictionary |
	dictionary := SharedDictionary new: 4.
	dictionary at: #kept put: 1.
	self should: [ dictionary at: #owned put: OrderedCollection new ] raise: BoundaryViolation.
	self should: [ dictionary at: OrderedCollection new put: 2 ] raise: BoundaryViolation.
	self assert: 1 equals: dictionary size.
	self deny: (dictionary includesKey: #owned).
	self assert: 1 equals: (dictionary at: #kept).
	"Values, shared references and protocol objects pass."
	dictionary at: #reference put: dictionary reference readOnly.
	dictionary at: #association put: 1 -> 'one'.
	self assert: (dictionary at: #reference) isReadOnly.
	self assert: 'one' equals: (dictionary at: #association) value
]

{ #category : #tests }
SharedDictionaryTest >> testReadersInOtherProcessesReadThroughTheReadOnlyReference [
	"The writer hands out the read-only reference; a reader builds its facade with on: and
	reads what the writer published; a write through the read-only view fails with
	OwnershipError before anything is inspected (§4.14.2)."
	| dictionary reader writer |
	dictionary := SharedDictionary new.
	dictionary at: #answer put: 42.
	reader := [ :reference | [ (SharedDictionary on: reference) at: #answer ] future ] value: dictionary readOnly reference.
	self assert: 42 equals: reader value.
	writer := [ :reference |
		[ [ (SharedDictionary on: reference) at: #answer put: 0. #written ] on: OwnershipError do: [ :e | e return: #refused ] ] future ]
			value: dictionary readOnly reference.
	self assert: #refused equals: writer value.
	self assert: 42 equals: (dictionary at: #answer).
	self assert: dictionary readOnly isReadOnly.
	self should: [ dictionary readOnly at: #answer put: 1 ] raise: OwnershipError.
	self should: [ dictionary readOnly removeKey: #answer ] raise: OwnershipError.
	self assert: 42 equals: (dictionary readOnly at: #answer)
]

{ #category : #tests }
SharedDictionaryTest >> testEnumeratesAsAnIterableOverItsValues [
	| dictionary values keys pairs |
	dictionary := SharedDictionary new: 3.
	dictionary at: #a put: 1; at: #b put: 2; at: #c put: 3; at: #d put: 4.
	self assert: dictionary isIterable.
	self deny: dictionary isCollection.
	values := OrderedCollection new.
	dictionary do: [ :each | values add: each ].
	self assert: #(1 2 3 4) asArray equals: values asArray sorted.
	keys := OrderedCollection new.
	dictionary keysDo: [ :each | keys add: each ].
	self assert: #(#a #b #c #d) asArray equals: keys asArray sorted.
	pairs := OrderedCollection new.
	dictionary associationsDo: [ :each | pairs add: each ].
	self assert: (pairs includes: #b -> 2).
	self assert: 10 equals: (dictionary inject: 0 into: [ :sum :each | sum + each ]).
	self assert: (dictionary includes: 3).
	self assert: (dictionary detect: [ :each | each even ]) even.
	self assert: #(2 3 4 5) asArray equals: (dictionary collect: [ :each | each + 1 ]) asArray sorted.
	"D174 (5), slice WS-L1c: collect: answers an owned Dictionary with the same keys."
	self assert: Dictionary equals: (dictionary collect: [ :each | each + 1 ]) class.
	self assert: 3 equals: ((dictionary collect: [ :each | each + 1 ]) at: #b).
	self assert: #(#c #d) asArray equals: (dictionary select: [ :each | each > 2 ]) keys asArray sorted.
	self assert: (dictionary select: [ :each | each > 2 ]) isCollection
]

{ #category : #tests }
SharedDictionaryTest >> testSeveralWritersLoseNoWrite [
	"ADR-019 H.3 (§4.14.2: compound operations are atomic in a transaction): four futures, each
	with its own facade over the read-write reference, bind ten keys each in a dictionary of two
	buckets — every update rebuilds a chain another writer may be rebuilding — and increment one
	key inside transactions of their own. A conflict runs the losing update again (§16.5), so the
	forty keys are bound to their values, the counter counted every increment, and the count is
	the number of entries."
	| dictionary writers |
	dictionary := SharedDictionary new: 2.
	dictionary at: #hits put: 0.
	writers := (1 to: 4) collect: [ :w |
		[ :reference |
			[ | mine |
			  mine := SharedDictionary on: reference.
			  1 to: 10 do: [ :k |
				mine at: w * 100 + k put: w.
				Transaction atomic: [ mine at: #hits put: (mine at: #hits) + 1 ].
				Processor yield ].
			  #done ] future ] value: dictionary reference ].
	writers do: [ :each | self assert: #done equals: each value ].
	self assert: 40 equals: (dictionary at: #hits).
	self assert: 41 equals: dictionary size.
	self assert: 41 equals: dictionary keys size.
	1 to: 4 do: [ :w | 1 to: 10 do: [ :k | self assert: w equals: (dictionary at: w * 100 + k) ] ]
]

{ #category : #tests }
SharedDictionaryTest >> testAReaderNeverSeesTheCountAndTheChainsDisagree [
	"ADR-019 H.3 (§3.3: a commit is one event; §16.3: a transaction reads one consistent view):
	two writers bind twenty keys each and remove every other one again while two readers, through
	the read-only reference, compare the count with the entries of the chains inside one
	transaction at a time. Every update publishes its chain and the count together, so no reader
	finds them apart, and at the end the count is exact."
	| dictionary start writers readers |
	dictionary := SharedDictionary new: 4.
	start := SharedStorage size: 1 initial: false.
	writers := (1 to: 2) collect: [ :w |
		[ :reference :go |
			[ | mine |
			  mine := SharedDictionary on: reference.
			  [ go at: 1 ] whileFalse: [ Processor yield ].
			  1 to: 20 do: [ :k |
				mine at: w * 100 + k put: k.
				k even ifTrue: [ mine removeKey: w * 100 + k - 1 ].
				Processor yield ].
			  #done ] future ] value: dictionary reference value: start ].
	readers := (1 to: 2) collect: [ :r |
		[ :reference :go |
			[ | mine var apart |
			  mine := SharedDictionary on: reference.
			  apart := 0.
			  [ go at: 1 ] whileFalse: [ Processor yield ].
			  1 to: 40 do: [ :k |
				(Transaction atomic: [ mine size = mine keys size ]) ifFalse: [ apart := apart + 1 ].
				Processor yield ].
			  apart ] future ] value: dictionary readOnly reference value: start ].
	start at: 1 put: true.
	writers do: [ :each | self assert: #done equals: each value ].
	readers do: [ :each | self assert: 0 equals: each value ].
	self assert: 20 equals: dictionary size.
	self assert: 20 equals: dictionary keys size
]

{ #category : #tests }
SharedDictionaryTest >> testRacingIfAbsentPutBindsOneValue [
	"ADR-019 H.3: four futures race at:ifAbsentPut: on one key. Each block runs outside any
	transaction, and the store binds its value only while the key is still absent, so exactly one
	value is bound and every future answers that one."
	| dictionary racers answers |
	dictionary := SharedDictionary new: 1.
	racers := (1 to: 4) collect: [ :w |
		[ :reference | [ (SharedDictionary on: reference) at: #owner ifAbsentPut: [ w ] ] future ]
			value: dictionary reference ].
	answers := racers collect: [ :each | each value ].
	self assert: 1 equals: dictionary size.
	self assert: ((1 to: 4) includes: (dictionary at: #owner)).
	self assert: (answers allSatisfy: [ :each | each = (dictionary at: #owner) ])
]

{ #category : #tests }
SharedDictionaryTest >> testUpdatesInsideATransactionCommitTogetherOrNotAtAll [
	"Flattened nesting (§18.1): the updates of a caller's transaction are part of it, so they
	commit together, and an abort undoes all of them, the count included (§16.1)."
	| dictionary |
	dictionary := SharedDictionary new: 4.
	Transaction atomic: [ dictionary at: #a put: 1; at: #b put: 2 ].
	self assert: 2 equals: dictionary size.
	[ Transaction atomic: [
		dictionary at: #c put: 3.
		dictionary removeKey: #a.
		Error signal: 'abort' ] ] on: Error do: [ :e | e return: nil ].
	self assert: 2 equals: dictionary size.
	self assert: #(#a #b) asArray equals: dictionary keys sorted.
	self deny: (dictionary includesKey: #c).
	self assert: 1 equals: (dictionary at: #a)
]

{ #category : #tests }
SharedDictionaryTest >> testArgumentsAreChecked [
	self should: [ SharedDictionary new: 0 ] raise: InvalidArgument.
	self should: [ SharedDictionary on: (SharedStorage size: 1 initial: nil) ] raise: InvalidArgument.
	self should: [ SharedDictionary on: 3 ] raise: InvalidArgument.
	self assert: 32 equals: SharedDictionary new bucketCount
]
