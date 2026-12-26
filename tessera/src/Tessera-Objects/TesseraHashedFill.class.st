"I place the keys of the Sets and the Dictionaries that a codec fills together. Objects that may refer to each other in any order are made empty first and filled then (TesseraObjectCodec fillAll:into:, copyGraphOf:sharing:), and a Set and a Dictionary place what they hold by its hash and its equality. An Array, an OrderedCollection and a Dictionary have those of what they hold, and so may a resident, whose class defines them. A key placed while it is empty is not found again, and is taken for every other empty one of its size, so that entries are lost.

So the codec fills everything else first. Then each collection gets what it is to hold (add:slots:keys:), whatever the hashes: whoever enumerates it or asks its size is answered from now on. Then I place the keys (fill), first where the kernel's classes alone decide, last where a resident's own hash is asked, which may read anything. A Dictionary that the equality of a key reads is placed before the two are compared.

Whatever a turn committed can be filled, on every replica, now or from a checkpoint, and nothing is lost by it: a home whose replicas could not apply an entry would answer nobody again. A turn may change a key after it has placed it. The key may then hold itself, or the same few Arrays over and over, each twice in the next, and have a hash that takes longer than any turn; it may be equal to another, or its class's = or hash may fail. So I count before I ask for a hash. A hash that reads up to light objects and values is always asked for. What the others read, and what the comparisons of keys with the same hash read, comes out of one budget for the whole fill (left). A key that has no place then stays in its collection, held and enumerated and not found (TesseraKeyTable keep:); no turn could have looked it up either.

What a resident's own = or hash does is its own: I neither count it nor follow it, and it may not end. Where the codec fills what is committed, one that signals leaves its key without a place (keepFailingKeys); one that looks something up in a collection whose keys are such residents may be asked before that is placed."
Class {
	#name : #TesseraHashedFill,
	#superclass : #IdentityObject,
	#instVars : [ 'codec', 'collections', 'slots', 'keys', 'waiting', 'reading', 'costs', 'counts', 'asking', 'left', 'keepsFailing' ],
	#category : 'Tessera-Objects'
}

{ #category : #'instance creation' }
TesseraHashedFill class >> on: aCodec [
	^ self new setCodec: aCodec; yourself
]

{ #category : #accessing }
TesseraHashedFill class >> light [
	"How much a hash may read that is asked for in any case: 64 objects and values."
	^ 64
]

{ #category : #accessing }
TesseraHashedFill class >> budget [
	"What the hashes above light and the comparisons of one fill may read together, beside light for each key: 2^20 objects and values, more than a turn could under its work bound (TesseraProfile turnWork), and about a second's work. A key whose equality reads as much counts as one without end."
	^ 1048576
]

{ #category : #filling }
TesseraHashedFill >> add: aCollection slots: someSlots keys: someKeys [
	"aCollection, a Set or a Dictionary, is one of the fill and holds someSlots, its members or its Associations, from now on; it finds them after fill. someKeys, in the same order, are the slots' keys, or in a copy the originals of these, which are complete."
	collections add: aCollection.
	waiting add: aCollection.
	slots at: aCollection put: someSlots.
	keys at: aCollection put: someKeys.
	left := left + (self class light * someSlots size).
	TesseraKeyTable hold: someSlots in: aCollection
]

{ #category : #filling }
TesseraHashedFill >> fill [
	"Place the keys of every collection added."
	collections do: [ :each | ((keys at: each) anySatisfy: [ :key | self asksResidents: key ]) ifFalse: [ self place: each ] ].
	collections do: [ :each | self place: each ]
]

{ #category : #filling }
TesseraHashedFill >> keepFailingKeys [
	"From now on a key whose = or hash, a resident's class's own, signals is one without a place; without me the signal goes on to whoever fills."
	keepsFailing := true
]

{ #category : #placing }
TesseraHashedFill >> place: aCollection [
	"Place the keys of aCollection, those with a light hash first, so that no other takes the budget from them; nothing for one that is no part of the fill or has had its turn."
	| held known table heavy |
	(waiting includes: aCollection) ifFalse: [ ^ self ].
	waiting remove: aCollection.
	held := slots at: aCollection.
	known := keys at: aCollection.
	table := TesseraKeyTable room: held size.
	heavy := OrderedCollection new.
	1 to: held size do: [ :i |
		(self costOf: (known at: i)) <= self class light
			ifTrue: [ self place: (held at: i) key: (known at: i) in: table ]
			ifFalse: [ heavy add: i ] ].
	heavy do: [ :i | | cost |
		cost := self costOf: (known at: i).
		(cost < self class budget and: [ self spend: cost ])
			ifTrue: [ self place: (held at: i) key: (known at: i) in: table ]
			ifFalse: [ table keep: (held at: i) ] ].
	table installIn: aCollection
]

{ #category : #placing }
TesseraHashedFill >> place: aSlot key: aKey in: aTable [
	"Place aSlot, whose key aKey is or is the original of, or keep it where that cannot be done."
	| placed |
	placed := [ aTable place: aSlot known: aKey unless: [ :other | self is: aKey sameAs: other ] ].
	((keepsFailing and: [ self asksResidents: aKey ])
		ifTrue: [ placed on: Exception do: [ :e | (e isKindOf: ResourceExhausted) ifTrue: [ e pass ] ifFalse: [ e return: false ] ] ]
		ifFalse: [ placed value ])
		ifFalse: [ aTable keep: aSlot ]
]

{ #category : #placing }
TesseraHashedFill >> spend: aCount [
	"Whether the budget has aCount left, which are then spent."
	left < aCount ifTrue: [ ^ false ].
	left := left - aCount.
	^ true
]

{ #category : #comparing }
TesseraHashedFill >> is: aKey sameAs: anotherKey [
	"Whether two keys with the same hash are equal, or cannot be told apart within the budget."
	((self countOf: aKey) < self class budget and: [ (self countOf: anotherKey) < self class budget ]) ifFalse: [ ^ true ].
	^ self compare: aKey with: anotherKey
]

{ #category : #comparing }
TesseraHashedFill >> compare: anObject with: anotherObject [
	"anObject = anotherObject, what it reads spent; true once nothing is left. Arrays and OrderedCollections are compared here as SequenceableCollection compares them, so that what differs early costs little."
	| class |
	class := Behavior classOf: anObject.
	(Array == class or: [ OrderedCollection == class ]) ifFalse: [
		(self spend: ((self countOf: anObject) min: (self countOf: anotherObject))) ifFalse: [ ^ true ].
		^ anObject = anotherObject ].
	(self spend: 1) ifFalse: [ ^ true ].
	class == (Behavior classOf: anotherObject) ifFalse: [ ^ false ].
	anObject size = anotherObject size ifFalse: [ ^ false ].
	1 to: anObject size do: [ :i | (self compare: (anObject at: i) with: (anotherObject at: i)) ifFalse: [ ^ false ] ].
	^ true
]

{ #category : #counting }
TesseraHashedFill >> costOf: anObject [
	"How many objects and values the hash of anObject, a key or a part of one, reads: of an Array or an OrderedCollection the first eight elements, of a Dictionary the keys; the budget for one that holds itself."
	| var cost class reads |
	class := Behavior classOf: anObject.
	(self readsContents: class) ifFalse: [ ^ 1 ].
	(costs at: anObject ifAbsent: [ nil ]) ifNotNil: [ :known | ^ known ].
	(self isKernels: class) ifFalse: [
		(codec isStandIn: anObject) ifFalse: [ asking add: anObject ].
		costs at: anObject put: 1.
		^ 1 ].
	costs at: anObject put: self class budget.
	cost := 1.
	reads := [ :each |
		cost := cost + (self costOf: each) min: self class budget.
		(asking notEmpty and: [ asking includes: each ]) ifTrue: [ asking add: anObject ] ].
	Dictionary == class ifTrue: [ anObject keysDo: reads ] ifFalse: [ 1 to: (anObject size min: 8) do: [ :i | reads value: (anObject at: i) ] ].
	costs at: anObject put: cost.
	^ cost
]

{ #category : #counting }
TesseraHashedFill >> countOf: anObject [
	"How many objects and values the equality of anObject, a key or a part of one, reads, each as often as it is read; the budget for one that holds itself. Every Dictionary of the fill among them is placed on the way, since its equality looks its keys up."
	| var count class |
	class := Behavior classOf: anObject.
	((self readsContents: class) and: [ self isKernels: class ]) ifFalse: [ ^ 1 ].
	(counts at: anObject ifAbsent: [ nil ]) ifNotNil: [ :known | ^ known ].
	counts at: anObject put: self class budget.
	count := 1.
	(Dictionary == class ifTrue: [ anObject keys , anObject values ] ifFalse: [ anObject ]) do: [ :each | count := count + (self countOf: each) min: self class budget ].
	Dictionary == class ifTrue: [ self place: anObject ].
	counts at: anObject put: count.
	^ count
]

{ #category : #testing }
TesseraHashedFill >> asksResidents: aKey [
	"Whether the hash of aKey asks a resident for one that its class defines."
	self costOf: aKey.
	^ asking notEmpty and: [ asking includes: aKey ]
]

{ #category : #testing }
TesseraHashedFill >> readsContents: aClass [
	"The codec's comparesContents:, asked once for each class."
	^ reading at: aClass ifAbsentPut: [ codec comparesContents: aClass ]
]

{ #category : #testing }
TesseraHashedFill >> isKernels: aClass [
	"Whether aClass, whose equality reads contents, is one of the kernel's and not a resident's."
	^ Array == aClass or: [ OrderedCollection == aClass or: [ Dictionary == aClass ] ]
]

{ #category : #initialization }
TesseraHashedFill >> setCodec: aCodec [
	codec := aCodec.
	keepsFailing := false.
	left := self class budget.
	collections := OrderedCollection new.
	slots := IdentityDictionary new.
	keys := IdentityDictionary new.
	waiting := IdentitySet new.
	reading := IdentityDictionary new.
	costs := IdentityDictionary new.
	counts := IdentityDictionary new.
	asking := IdentitySet new
]
