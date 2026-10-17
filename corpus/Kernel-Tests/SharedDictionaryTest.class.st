"SharedDictionary (ADR-011 H.2): the single-writer dictionary over shared cells. The
dictionary protocol under the familiar names (at:, at:put:, at:ifAbsent:, at:ifAbsentPut:,
removeKey:, keys, size, includesKey:), collisions inside one bucket (a dictionary of one bucket
chains every entry), the boundary rule on keys and values, readers in other processes through the
read-only reference (reads work, a write fails with OwnershipError before anything is inspected),
the Iterable protocol over the values and the owned results of select: and collect:."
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
	self assert: #(1 2 3 4 5) equals: dictionary keys sorted.
	dictionary removeKey: 3.
	self assert: #(1 2 4 5) equals: dictionary keys sorted.
	self assert: 16 equals: (dictionary at: 4).
	dictionary at: 4 put: 40.
	self assert: #(1 4 25 40) equals: dictionary values sorted.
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
	self assert: #(1 2 3 4) equals: values asArray sorted.
	keys := OrderedCollection new.
	dictionary keysDo: [ :each | keys add: each ].
	self assert: #(#a #b #c #d) equals: keys asArray sorted.
	pairs := OrderedCollection new.
	dictionary associationsDo: [ :each | pairs add: each ].
	self assert: (pairs includes: #b -> 2).
	self assert: 10 equals: (dictionary inject: 0 into: [ :sum :each | sum + each ]).
	self assert: (dictionary includes: 3).
	self assert: (dictionary detect: [ :each | each even ]) even.
	self assert: #(2 3 4 5) equals: (dictionary collect: [ :each | each + 1 ]) asArray sorted.
	self assert: #(#c #d) equals: (dictionary select: [ :each | each > 2 ]) keys asArray sorted.
	self assert: (dictionary select: [ :each | each > 2 ]) isCollection
]

{ #category : #tests }
SharedDictionaryTest >> testArgumentsAreChecked [
	self should: [ SharedDictionary new: 0 ] raise: InvalidArgument.
	self should: [ SharedDictionary on: (SharedStorage size: 1 initial: nil) ] raise: InvalidArgument.
	self should: [ SharedDictionary on: 3 ] raise: InvalidArgument.
	self assert: 32 equals: SharedDictionary new bucketCount
]
