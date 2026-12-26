"I am the table of a Set or a Dictionary while TesseraHashedFill places its keys, laid out as HashedCollection scans it: a slot, a member or an Association, stands at the remainder of its key's hash, or in the next free place after it. I ask each key for its hash once, and none whether it equals another. Keys with the same hash stand one behind the other in the order they came, and I note where the last one stands (ends), so that a thousand of them cost no more than others.

A slot whose key has no place (keep:) goes, once all others are placed, into a free place whose predecessor is free too, in a table less than half full. The scan for another key hardly ever meets it, then, and the collection can take entries for a while before it grows, which asks every key for its hash again."
Class {
	#name : #TesseraKeyTable,
	#superclass : #IdentityObject,
	#instVars : [ 'table', 'hashes', 'ends', 'kept', 'placed' ],
	#category : 'Tessera-Objects'
}

{ #category : #'instance creation' }
TesseraKeyTable class >> room: anInteger [
	"A table for anInteger slots."
	^ self new setRoom: anInteger; yourself
]

{ #category : #filling }
TesseraKeyTable class >> hold: someSlots in: aCollection [
	"aCollection holds someSlots from now on, none of them placed."
	| table |
	table := Array new: (self capacityFor: someSlots size).
	1 to: someSlots size do: [ :i | table at: i put: (someSlots at: i) ].
	aCollection tesseraTake: table tally: someSlots size
]

{ #category : #filling }
TesseraKeyTable >> place: aSlot [
	"Place aSlot by the hash of its key."
	self place: aSlot hash: (self keyOf: aSlot) hash.
	placed := placed + 1
]

{ #category : #filling }
TesseraKeyTable >> keep: aSlot [
	"aSlot is held, and not found."
	kept add: aSlot
]

{ #category : #filling }
TesseraKeyTable >> installIn: aCollection [
	"aCollection holds what I hold from now on."
	kept isEmpty ifFalse: [ self spreadKept ].
	aCollection tesseraTake: table tally: placed + kept size
]

{ #category : #private }
TesseraKeyTable >> place: aSlot hash: anInteger [
	"Every place between the first key of a hash and the last is taken, since the last went to the next free one: a scan may go on behind it."
	| var index var same |
	index := anInteger \\ table size + 1.
	same := false.
	[ (table at: index) isNil ] whileFalse: [ | hash |
		hash := hashes at: index.
		hash = anInteger ifTrue: [ same := true ].
		ends isEmpty ifFalse: [ index := ends at: hash ifAbsent: [ index ] ].
		index := index \\ table size + 1 ].
	table at: index put: aSlot.
	hashes at: index put: anInteger.
	same ifTrue: [ ends at: anInteger put: index ]
]

{ #category : #private }
TesseraKeyTable >> spreadKept [
	"A larger table, the slots placed in it by their hashes, then the kept ones, for each of which there is a free place with a free predecessor: the table has more than twice as many places as slots placed, and four more for each kept."
	| old oldHashes var index |
	old := table.
	oldHashes := hashes.
	self setTable: (self class capacityFor: placed + (2 * kept size) * 2).
	1 to: old size do: [ :i | (old at: i) ifNotNil: [ :slot | self place: slot hash: (oldHashes at: i) ] ].
	index := 1.
	kept do: [ :slot |
		index := index + 1.
		[ (table at: index) isNil and: [ (table at: index - 1) isNil ] ] whileFalse: [ index := index + 1 ].
		table at: index put: slot ]
]

{ #category : #private }
TesseraKeyTable class >> capacityFor: anInteger [
	"The size of a table with anInteger slots that is at most three quarters full, as HashedCollection has it: 8 or twice as much, as often as needed."
	| var capacity |
	capacity := 8.
	[ anInteger * 4 > (capacity * 3) ] whileTrue: [ capacity := capacity * 2 ].
	^ capacity
]

{ #category : #private }
TesseraKeyTable >> keyOf: aSlot [
	^ (Behavior classOf: aSlot) == Association ifTrue: [ aSlot key ] ifFalse: [ aSlot ]
]

{ #category : #initialization }
TesseraKeyTable >> setRoom: anInteger [
	kept := OrderedCollection new.
	placed := 0.
	self setTable: (self class capacityFor: anInteger)
]

{ #category : #initialization }
TesseraKeyTable >> setTable: anInteger [
	table := Array new: anInteger.
	hashes := Array new: anInteger.
	ends := Dictionary new
]
