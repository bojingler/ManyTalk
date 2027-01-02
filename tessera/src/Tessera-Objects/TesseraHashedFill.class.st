"I place the keys of the Sets and the Dictionaries that a codec fills together. Objects that may refer to each other in any order are made empty first and filled then (TesseraObjectCodec fillAll:into:, copyGraphOf:sharing:), and a Set and a Dictionary place what they hold by its hash and its equality. An Array, an OrderedCollection, a Set and a Dictionary have those of what they hold, and so may a resident, whose class defines them. A key placed while it is empty is not found again, and is taken for every other empty one of its size, so that entries are lost.

So the codec fills everything else first. Then each collection gets what it is to hold (add:slots:keys:), whatever the hashes: whoever enumerates it or asks its size is answered from now on. Then I place the keys (fill), first where the kernel's classes alone decide, last where a resident's own hash is asked, which may read anything. I ask no key whether it equals another: two that are equal, since a turn changed one after it had placed it, stand one behind the other (TesseraKeyTable), the first is found, and nothing is lost.

Whatever a turn committed can be filled, on every replica, now or from a checkpoint: a home whose replicas could not apply an entry would answer nobody again. A turn may change a key after it has placed it, and the key may then hold itself, or the same few Arrays over and over, each twice in the next, and have a hash that takes longer than any turn; or its class's hash may fail. So I count what a hash reads before I ask for it. A key whose hash reads as much as bound has no place: it stays in its collection, held and enumerated and not found (TesseraKeyTable keep:), and no turn could look it up either. Every other key has one, whatever else is filled with it. So a key is found or not by what it holds alone: at every replica, after each entry, and in a home that is rebuilt from a checkpoint, which fills all its collections at once. What keys have in common costs nothing twice: I take the hash of each Array, OrderedCollection and Dictionary in them once (hashOf:), from those of its parts, as the kernel takes it.

What a resident's own hash does is its own: I neither count it nor follow it, and it may not end. So all of placing the keys that ask for one is done within the bounds that the codec was given for it, in a turn (TesseraObjectCodec askingHashesOf:during:); where an entry is applied there are none. And nothing of what it writes stays (hashAskedOf:). Where the codec fills what is committed, one that signals leaves its key without a place (keepFailingKeys); one that looks something up in a collection whose keys are such residents, the same or another, is asked again once that is placed (placeLate:)."
Class {
	#name : #TesseraHashedFill,
	#superclass : #IdentityObject,
	#instVars : [ 'codec', 'collections', 'slots', 'keys', 'waiting', 'reading', 'costs', 'asking', 'hashes', 'keepsFailing', 'hasFailed', 'looked', 'asked' ],
	#category : 'Tessera-Objects'
}

{ #category : #'instance creation' }
TesseraHashedFill class >> on: aCodec [
	^ self new setCodec: aCodec; yourself
]

{ #category : #accessing }
TesseraHashedFill class >> light [
	"How much a hash reads at most that the key itself is asked for, 64 objects and values; one that reads more is put together from those of its parts (hashOf:)."
	^ 64
]

{ #category : #accessing }
TesseraHashedFill class >> bound [
	"What the hash of a key with a place reads less than: 2^20 objects and values, more than a turn could under its work bound (TesseraProfile turnWork). A hash that reads as much counts as one without end."
	^ 1048576
]

{ #category : #filling }
TesseraHashedFill >> add: aCollection slots: someSlots keys: someKeys [
	"aCollection, a Set or a Dictionary, is one of the fill and holds someSlots, its members or its Associations, from now on; it finds them after fill. someKeys, in the same order, are the slots' keys, or in a copy the originals of these."
	collections add: aCollection.
	waiting add: aCollection.
	slots at: aCollection put: someSlots.
	keys at: aCollection put: someKeys.
	TesseraKeyTable hold: someSlots in: aCollection
]

{ #category : #filling }
TesseraHashedFill >> fill [
	"Place the keys of every collection added."
	collections do: [ :each | ((keys at: each) anySatisfy: [ :key | self asksResidents: key ]) ifFalse: [ self place: each ] ].
	self placeLate: (collections select: [ :each | waiting includes: each ]) asArray
]

{ #category : #accessing }
TesseraHashedFill >> asked [
	"The residents whose own hash placing the keys asked for, each once, after fill."
	^ asked asArray
]

{ #category : #filling }
TesseraHashedFill >> placeLate: someCollections [
	"Place the keys of someCollections, for which a resident's own hash is asked. That may look something up in one of them, the same or another, which is not placed yet, and may signal where it finds nothing: so all are placed again until no slot moves, sixteen times at most, and a key whose hash signals is one without a place meanwhile. What they look up is found then in whatever order they come, those that one entry brings as those that a checkpoint fills together. Where whoever fills is to hear of a hash that signals (keepFailingKeys), it is asked once more at the end. What every hash reads is counted before the first round, which is told it (placeAgain:)."
	| strict var before var rounds var same |
	someCollections isEmpty ifTrue: [ ^ self ].
	someCollections do: [ :each | (keys at: each) do: [ :key | self costOf: key ] ].
	strict := keepsFailing not.
	keepsFailing := true.
	self placeAgain: someCollections.
	before := self tablesOf: someCollections.
	rounds := 0.
	same := false.
	[ same or: [ rounds = 16 ] ] whileFalse: [ | after |
		self placeAgain: someCollections.
		after := self tablesOf: someCollections.
		same := self are: before sameAs: after.
		before := after.
		rounds := rounds + 1 ].
	(strict and: [ hasFailed ]) ifFalse: [ ^ self ].
	keepsFailing := false.
	self placeAgain: someCollections
]

{ #category : #filling }
TesseraHashedFill >> placeAgain: someCollections [
	"Place the keys of someCollections, whether they are placed or not, with nothing kept of the hashes taken before, within the codec's bounds for asking an application's class: each round has them anew, and is told how many keys there are and how many things their hashes read, those that two read once."
	hashes := IdentityDictionary new.
	hasFailed := false.
	someCollections do: [ :each | waiting add: each ].
	codec
		askingHashesOf: (someCollections inject: looked into: [ :sum :each | sum + (slots at: each) size ])
		during: [ someCollections do: [ :each | self place: each ] ]
]

{ #category : #private }
TesseraHashedFill >> tablesOf: someCollections [
	^ (someCollections collect: [ :each | each tesseraTable ]) asArray
]

{ #category : #private }
TesseraHashedFill >> are: someTables sameAs: others [
	"Whether each slot of someTables holds what the same slot of others does."
	1 to: someTables size do: [ :i | | one other |
		one := someTables at: i.
		other := others at: i.
		one size = other size ifFalse: [ ^ false ].
		1 to: one size do: [ :k | (one at: k) == (other at: k) ifFalse: [ ^ false ] ] ].
	^ true
]

{ #category : #filling }
TesseraHashedFill >> keepFailingKeys [
	"From now on a key whose hash, a resident's class's own, signals is one without a place; without me the signal goes on to whoever fills."
	keepsFailing := true
]

{ #category : #placing }
TesseraHashedFill >> place: aCollection [
	"Place the keys of aCollection; nothing where that is done."
	| held known table |
	(waiting includes: aCollection) ifFalse: [ ^ self ].
	waiting remove: aCollection.
	held := slots at: aCollection.
	known := keys at: aCollection.
	table := TesseraKeyTable room: held size.
	1 to: held size do: [ :i |
		(self costOf: (known at: i)) < self class bound
			ifTrue: [ self place: (held at: i) key: (known at: i) in: table ]
			ifFalse: [ table keep: (held at: i) ] ].
	table installIn: aCollection
]

{ #category : #placing }
TesseraHashedFill >> place: aSlot key: aKey in: aTable [
	"Place aSlot, whose key aKey is or is the original of, or keep it where its hash fails."
	| asked |
	asked := [ ((self costOf: aKey) <= self class light and: [ (self asksResidents: aKey) not ])
		ifTrue: [ aTable place: aSlot ]
		ifFalse: [ aTable place: aSlot by: (self hashOf: (aTable keyOf: aSlot)) ] ].
	(keepsFailing and: [ self asksResidents: aKey ]) ifFalse: [ ^ asked value ].
	asked on: Exception do: [ :e |
		((e isKindOf: ResourceExhausted) or: [ (e isKindOf: TransactionFailure) and: [ e isExhaustion ] ]) ifTrue: [ e pass ].
		hasFailed := true.
		aTable keep: aSlot.
		e return: nil ]
]

{ #category : #private }
TesseraHashedFill >> hashAskedOf: aResident [
	"The hash of aResident, which its class defines, asked in a transaction that is discarded, whatever comes of it: one that writes, into the key, into what it reads or into an activation on the stack, has written nothing. Else a hash could change what is committed, at each replica by itself, and leave an object in a loop of the home's that goes on after the transaction, where nothing is refused. Only the number comes out. It takes some 4 microseconds and fewer than 100 steps. Where a turn is to hear of a hash that signals (placeLate:), it is asked as it is, so that the turn hears its own exception: what it writes goes with the turn."
	keepsFailing ifFalse: [ ^ aResident hash ].
	^ [ Transaction atomicNested: [ TesseraHashesTaken new setNumber: aResident hash; signal ] ]
		on: TesseraHashesTaken
		do: [ :e | e return: e number ]
]

{ #category : #placing }
TesseraHashedFill >> hashOf: anObject [
	"The hash of anObject, a key with an end or a part of one, as it would answer it itself (SequenceableCollection, Set, Dictionary >> hash): of what has it from its contents taken once in this fill, for whoever holds it."
	| var hash class |
	class := Behavior classOf: anObject.
	(Array == class or: [ OrderedCollection == class or: [ codec isHashedClass: class ] ]) ifFalse: [
		^ ((reading at: class ifAbsentPut: [ codec comparesContents: class ]) and: [ (codec isStandIn: anObject) not ])
			ifTrue: [ self hashAskedOf: anObject ]
			ifFalse: [ anObject hash ] ].
	(hashes at: anObject ifAbsent: [ nil ]) ifNotNil: [ :known | ^ known ].
	(codec isHashedClass: class)
		ifTrue: [
			hash := anObject size.
			self keysOf: anObject do: [ :each | hash := hash bitXor: (self hashOf: each) ].
			hash := hash bitAnd: 16r3FFFFFFF ]
		ifFalse: [
			hash := class name hash.
			1 to: (anObject size min: 8) do: [ :i | hash := (hash bitXor: (self hashOf: (anObject at: i))) * 31 bitAnd: 16r3FFFFFFF ] ].
	hashes at: anObject put: hash.
	^ hash
]

{ #category : #counting }
TesseraHashedFill >> costOf: anObject [
	"How many objects and values the hash of anObject, a key or a part of one, reads: of an Array or an OrderedCollection the first eight elements, of a Set the members, of a Dictionary the keys; the bound for one that holds itself."
	| var cost class reads |
	class := Behavior classOf: anObject.
	(reading at: class ifAbsentPut: [ codec comparesContents: class ]) ifFalse: [ ^ 1 ].
	(costs at: anObject ifAbsent: [ nil ]) ifNotNil: [ :known | ^ known ].
	(Array == class or: [ OrderedCollection == class or: [ codec isHashedClass: class ] ]) ifFalse: [
		(codec isStandIn: anObject) ifFalse: [
			asking add: anObject.
			asked add: anObject ].
		costs at: anObject put: 1.
		^ 1 ].
	costs at: anObject put: self class bound.
	cost := 1.
	reads := [ :each |
		looked := looked + 1.
		cost := cost + (self costOf: each) min: self class bound.
		(asking notEmpty and: [ asking includes: each ]) ifTrue: [ asking add: anObject ] ].
	(codec isHashedClass: class) ifTrue: [ self keysOf: anObject do: reads ] ifFalse: [ 1 to: (anObject size min: 8) do: [ :i | reads value: (anObject at: i) ] ].
	costs at: anObject put: cost.
	^ cost
]

{ #category : #private }
TesseraHashedFill >> keysOf: aCollection do: aBlock [
	"aBlock with what the hash of aCollection reads: a Set's members, a Dictionary's keys."
	(Behavior classOf: aCollection) == Set ifTrue: [ aCollection do: aBlock ] ifFalse: [ aCollection keysDo: aBlock ]
]

{ #category : #counting }
TesseraHashedFill >> asksResidents: aKey [
	"Whether the hash of aKey asks a resident for one that its class defines."
	self costOf: aKey.
	^ asking notEmpty and: [ asking includes: aKey ]
]

{ #category : #initialization }
TesseraHashedFill >> setCodec: aCodec [
	codec := aCodec.
	keepsFailing := false.
	hasFailed := false.
	looked := 0.
	asked := OrderedCollection new.
	collections := OrderedCollection new.
	slots := IdentityDictionary new.
	keys := IdentityDictionary new.
	waiting := IdentitySet new.
	reading := IdentityDictionary new.
	costs := IdentityDictionary new.
	hashes := IdentityDictionary new.
	asking := IdentitySet new
]
