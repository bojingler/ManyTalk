"I know the hashed collections that a codec fills together, what each is to hold, in which order to fill them, and which key can be placed at all. Objects that may refer to each other in any order are made empty first and filled then (TesseraObjectCodec fillAll:into:, copyGraphOf:sharing:), and a Set and a Dictionary place what they hold by its hash and its equality. An Array, an OrderedCollection and a Dictionary have those of what they hold, and so has a resident whose class defines them.

The order: a key that is placed while it is empty is not found again, and is taken for every other empty one of its size, so that entries are lost. The codec fills everything else first and these collections last, in my order: each after the Dictionaries that the hash or the equality of its keys reads.

What can be placed (place:with:): a key was placed in a turn, under the turn's work bound, but a turn may change it afterwards. One that holds itself then has a hash without end, and one that holds the same few Arrays over and over, each twice in the next, has one that takes longer than any turn. An entry that holds such a key is committed, and every replica installs it, now or from a checkpoint: a home whose replicas could not would answer nobody again. So I count what the equality of a key reads, each object as often as it is read, up to unbounded; a key beyond it stays in its collection, and is not found, as no turn could find it either. The same holds for a key whose = or hash fails, where the codec fills what is committed (keepFailingKeys).

The collections of the fill are still empty: what one will hold are its slots (fill:with:), its members or its Associations. What anything else holds I read from it, without a message to a resident. A Set is equal to nothing but itself, so that what it holds plays no part in the hash of a key."
Class {
	#name : #TesseraFillOrder,
	#superclass : #IdentityObject,
	#instVars : [ 'codec', 'collections', 'slots', 'waiting', 'comparing', 'counts', 'order', 'keepsFailing' ],
	#category : 'Tessera-Objects'
}

{ #category : #'instance creation' }
TesseraFillOrder class >> on: aCodec [
	^ self new setCodec: aCodec; yourself
]

{ #category : #accessing }
TesseraFillOrder class >> unbounded [
	"How much of a key counts as without end: 2^20 objects and values, more than a turn could compare under its work bound (TesseraProfile turnWork)."
	^ 1048576
]

{ #category : #adding }
TesseraFillOrder >> fill: aCollection with: someSlots [
	"aCollection, a Set or a Dictionary, is one of the fill, and is to hold someSlots; in a copy, whose originals I know, it holds them already."
	collections add: aCollection.
	waiting add: aCollection.
	slots at: aCollection put: someSlots
]

{ #category : #ordering }
TesseraFillOrder >> inOrderDo: aBlock [
	"aBlock with each collection of the fill, its slots and their keys, in the order to fill them."
	collections do: [ :each | self place: each ].
	order do: [ :each | aBlock value: each value: (slots at: each) value: (self keysOf: each) ]
]

{ #category : #placing }
TesseraFillOrder >> keepFailingKeys [
	"From now on a key for which the = or the hash of a resident's class signals is one that cannot be placed; without me the signal goes on to whoever fills."
	keepsFailing := true
]

{ #category : #placing }
TesseraFillOrder >> place: aKey with: aBlock [
	"What aBlock answers, which places aKey and says whether it did; false where aKey cannot be placed."
	(self countOf: aKey) < self class unbounded ifFalse: [ ^ false ].
	keepsFailing ifFalse: [ ^ aBlock value ].
	^ aBlock on: Exception do: [ :e | e return: false ]
]

{ #category : #ordering }
TesseraFillOrder >> place: aCollection [
	"aCollection's turn, once what its keys read has had its own; nothing for one that is no part of the fill or has had its turn."
	(waiting includes: aCollection) ifFalse: [ ^ self ].
	waiting remove: aCollection.
	(self keysOf: aCollection) do: [ :each | self countOf: each ].
	order add: aCollection
]

{ #category : #counting }
TesseraFillOrder >> countOf: anObject [
	"How many objects and values the equality of anObject, a key or a part of one, reads; unbounded for one that holds itself. Every Dictionary of the fill among them has its turn on the way."
	| var count |
	(comparing at: (Behavior classOf: anObject) ifAbsentPut: [ codec comparesContents: (Behavior classOf: anObject) ]) ifFalse: [ ^ 1 ].
	(counts at: anObject ifAbsent: [ nil ]) ifNotNil: [ :known | ^ known ].
	(codec isStandIn: anObject) ifTrue: [ ^ 1 ].
	counts at: anObject put: self class unbounded.
	count := 1.
	(self partsOf: anObject) do: [ :each | count := count + (self countOf: each) min: self class unbounded ].
	self place: anObject.
	counts at: anObject put: count.
	^ count
]

{ #category : #counting }
TesseraFillOrder >> keysOf: aCollection [
	"What aCollection, one of the fill, places by its hash."
	| held |
	held := slots at: aCollection.
	^ (codec is: aCollection kindOf: Dictionary) ifTrue: [ held collect: [ :each | each key ] ] ifFalse: [ held ]
]

{ #category : #counting }
TesseraFillOrder >> partsOf: anObject [
	"Everything anObject holds, or will once it is filled."
	| class held |
	class := Behavior classOf: anObject.
	(Array == class or: [ OrderedCollection == class ]) ifTrue: [ ^ anObject ].
	held := slots at: anObject ifAbsent: [ ^ codec childrenOf: anObject ].
	^ (held collect: [ :each | each key ]) asArray , (held collect: [ :each | each value ]) asArray
]

{ #category : #initialization }
TesseraFillOrder >> setCodec: aCodec [
	codec := aCodec.
	keepsFailing := false.
	collections := OrderedCollection new.
	slots := IdentityDictionary new.
	waiting := IdentitySet new.
	comparing := IdentityDictionary new.
	counts := IdentityDictionary new.
	order := OrderedCollection new
]
