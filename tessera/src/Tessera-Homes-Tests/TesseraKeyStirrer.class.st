"A helper of Tessera-Homes-Tests: I change keys at random inside a turn, by the rules of tessera/docs/modelling.md (TesseraHomeTest >> testStirredKeysAreFoundAlikeAtEveryReplica). pool holds twelve objects: four Arrays of two numbers, four Arrays that hold one of these, four crates that hold one of either (TesseraCrateFixture, a hash of its class's own). registers holds two Dictionaries and two Sets, whose keys are some of the twelve. I am a turn's own, made from a seed and dropped at its end."
Class {
	#name : #TesseraKeyStirrer,
	#superclass : #IdentityObject,
	#instVars : [ 'pool', 'registers', 'random' ],
	#category : 'Tessera-Homes-Tests'
}

{ #category : #'instance creation' }
TesseraKeyStirrer class >> newPool [
	| base nested crates |
	base := ((1 to: 4) collect: [ :i | { i. i * 10 } ]) asArray.
	nested := ((1 to: 4) collect: [ :i | { base at: i. i } ]) asArray.
	crates := ((1 to: 4) collect: [ :i | TesseraCrateFixture label: i printString contents: ((i odd ifTrue: [ base ] ifFalse: [ nested ]) at: i) ]) asArray.
	^ base , nested , crates
]

{ #category : #'instance creation' }
TesseraKeyStirrer class >> newRegisters [
	^ { Dictionary new. Dictionary new. Set new. Set new }
]

{ #category : #'instance creation' }
TesseraKeyStirrer class >> pool: anArray registers: someCollections seed: anInteger [
	^ self new setPool: anArray registers: someCollections seed: anInteger; yourself
]

{ #category : #asking }
TesseraKeyStirrer >> answers [
	"Of each register how many keys it has, and for each of the twelve what is found under an equal one: the value, or whether it is a member."
	| found |
	found := OrderedCollection new.
	registers do: [ :register |
		found add: (self keysOf: register) size.
		pool do: [ :each | | asked |
			asked := self equalTo: each.
			found add: ((self isDictionary: register) ifTrue: [ register at: asked ifAbsent: [ #none ] ] ifFalse: [ register includes: asked ]) ] ].
	^ found asArray
]

{ #category : #stirring }
TesseraKeyStirrer >> change: anArray [
	"Change one number of anArray, one of the first four. Each register with a key that reads it has these keys taken out before and put back after, or is sent rehash."
	| concerned out |
	concerned := registers select: [ :each | (self keysOf: each) anySatisfy: [ :key | self does: key read: anArray ] ].
	out := concerned collect: [ :each | (self next: 2) = 0 ifTrue: [ nil ] ifFalse: [ self takeFrom: each whatReads: anArray ] ].
	anArray at: (self next: 2) + 1 put: (self next: 4).
	1 to: concerned size do: [ :i |
		(out at: i)
			ifNil: [ (concerned at: i) rehash ]
			ifNotNil: [ :taken | taken do: [ :pair | self put: pair first value: pair last in: (concerned at: i) ] ] ]
]

{ #category : #asking }
TesseraKeyStirrer >> does: aKey read: anObject [
	"Whether the hash of aKey reads anObject."
	aKey == anObject ifTrue: [ ^ true ].
	aKey class == Array ifTrue: [ ^ aKey anySatisfy: [ :each | self does: each read: anObject ] ].
	^ aKey class == TesseraCrateFixture and: [ self does: aKey contents read: anObject ]
]

{ #category : #asking }
TesseraKeyStirrer >> equalTo: anObject [
	anObject class == Array ifTrue: [ ^ (anObject collect: [ :each | self equalTo: each ]) copy ].
	anObject class == TesseraCrateFixture ifTrue: [ ^ TesseraCrateFixture label: 'asked' contents: (self equalTo: anObject contents) ].
	^ anObject
]

{ #category : #asking }
TesseraKeyStirrer >> isDictionary: aRegister [
	^ aRegister class == Dictionary
]

{ #category : #asking }
TesseraKeyStirrer >> keysOf: aRegister [
	^ (self isDictionary: aRegister) ifTrue: [ aRegister keys asArray ] ifFalse: [ aRegister asArray ]
]

{ #category : #stirring }
TesseraKeyStirrer >> next: anInteger [
	"A number from 0 up to and without anInteger, the same for the same seed."
	random := random * 1103515245 + 12345 \\ 2147483648.
	^ random // 65536 \\ anInteger
]

{ #category : #stirring }
TesseraKeyStirrer >> put: aKey value: anObject in: aRegister [
	(self isDictionary: aRegister) ifTrue: [ aRegister at: aKey put: anObject ] ifFalse: [ aRegister add: aKey ]
]

{ #category : #stirring }
TesseraKeyStirrer >> remove: aKey from: aRegister [
	(self isDictionary: aRegister) ifTrue: [ aRegister removeKey: aKey ifAbsent: [ nil ] ] ifFalse: [ aRegister remove: aKey ifAbsent: [ nil ] ]
]

{ #category : #initialization }
TesseraKeyStirrer >> setPool: anArray registers: someCollections seed: anInteger [
	pool := anArray.
	registers := someCollections.
	random := anInteger
]

{ #category : #stirring }
TesseraKeyStirrer >> stir: aCount [
	"aCount steps, each of which changes a key, stores one or takes one out."
	aCount timesRepeat: [ | what register key |
		what := self next: 5.
		register := registers at: (self next: 4) + 1.
		key := pool at: (self next: 12) + 1.
		what < 2 ifTrue: [ self change: (pool at: (self next: 4) + 1) ].
		(what = 2 or: [ what = 3 ]) ifTrue: [ self put: key value: (self next: 100) in: register ].
		what = 4 ifTrue: [ self remove: key from: register ] ]
]

{ #category : #stirring }
TesseraKeyStirrer >> takeFrom: aRegister whatReads: anObject [
	"{ key. value } of each key of aRegister that reads anObject, taken out of it."
	| taken |
	taken := ((self keysOf: aRegister) select: [ :key | self does: key read: anObject ]) collect: [ :key |
		{ key. (self isDictionary: aRegister) ifTrue: [ aRegister at: key ifAbsent: [ nil ] ] ifFalse: [ nil ] } ].
	taken do: [ :pair | self remove: pair first from: aRegister ].
	^ taken
]
