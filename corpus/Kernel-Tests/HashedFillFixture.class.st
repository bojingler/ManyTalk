"Fixture of the hashed collections' filling (slice WS-K100; the size audit's F25): the loops a
program writes, one collection filled from another element by element, or entry by entry, which
mt-interp's tests/image.rs sends and counts in interpreter steps, and HashedWalkTest in probes."
Class {
	#name : #HashedFillFixture,
	#superclass : #IdentityObject,
	#category : 'Kernel-Tests'
}

{ #category : #fixtures }
HashedFillFixture class >> integersFrom: start to: stop [
	"An Array of the Integers from start to stop, whose hashes the image's salt scatters."
	^ (start to: stop) asArray
]

{ #category : #fixtures }
HashedFillFixture class >> objects: count [
	"An Array of count fresh identity objects, for the weak collections, which refuse values."
	^ (1 to: count) asArray collect: [ :each | WeakElementFixture number: each ]
]

{ #category : #filling }
HashedFillFixture class >> add: aCollection to: target [
	"A program's own loop, beside target's addAll:."
	aCollection do: [ :each | target add: each ].
	^ target
]

{ #category : #filling }
HashedFillFixture class >> put: keys in: target [
	"Each of keys stored in target as a key and its own value."
	keys do: [ :each | target at: each put: each ].
	^ target
]

{ #category : #filling }
HashedFillFixture class >> store: aDictionary in: target [
	"A program's own loop over a dictionary's entries, beside target's addAll:."
	aDictionary keysAndValuesDo: [ :key :value | target at: key put: value ].
	^ target
]

{ #category : #filling }
HashedFillFixture class >> select: step from: aCollection [
	"The Integers of aCollection that step divides: all of them, half or one, by select:."
	^ aCollection select: [ :each | each \\ step = 0 ]
]
