"I am the table of a Set or a Dictionary while TesseraHashedFill places its keys, laid out as HashedCollection scans it: a slot, a member or an Association, stands at the remainder of its key's hash, or in the next free place after it. I keep each hash, so that keys are compared only where their hashes are the same, and none is asked for twice.

A slot whose key has no place (keep:) goes, once all others are placed, into a free place whose predecessor is free too, in a table at most half full. The scan for another key hardly ever meets it, then, and the collection can take entries for a while before it grows, which asks every key for its hash again."
Class {
	#name : #TesseraKeyTable,
	#superclass : #IdentityObject,
	#instVars : [ 'table', 'hashes', 'known', 'kept', 'placed' ],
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
TesseraKeyTable >> place: aSlot known: aKey unless: aBlock [
	"Place aSlot by the hash of its key and answer true; false, and nothing placed, where aBlock answers true for what is known of a key with the same hash. aKey is what is known of this one."
	| hash var index |
	hash := (self keyOf: aSlot) hash.
	index := hash \\ table size + 1.
	[ (table at: index) isNil ] whileFalse: [
		((hashes at: index) = hash and: [ aBlock value: (known at: index) ]) ifTrue: [ ^ false ].
		index := index \\ table size + 1 ].
	table at: index put: aSlot.
	hashes at: index put: hash.
	known at: index put: aKey.
	placed := placed + 1.
	^ true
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
TesseraKeyTable >> spreadKept [
	"A larger table, the slots placed in it by their hashes, then the kept ones, for each of which there is a free place with a free predecessor: the table has more than twice as many places as slots placed, and four more for each kept."
	| old var index |
	old := table.
	table := Array new: (self class capacityFor: placed + (2 * kept size) * 2).
	1 to: old size do: [ :i |
		(old at: i) ifNotNil: [ :slot |
			index := (hashes at: i) \\ table size + 1.
			[ (table at: index) isNil ] whileFalse: [ index := index \\ table size + 1 ].
			table at: index put: slot ] ].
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
	table := Array new: (self class capacityFor: anInteger).
	hashes := Array new: table size.
	known := Array new: table size.
	kept := OrderedCollection new.
	placed := 0
]
