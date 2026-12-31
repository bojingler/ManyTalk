"A hash table of chained entries, as many buckets as a power of two. A key answers customHash, since a hash of an
object's identity differs from one system to the next.
Ported from Core/SomDictionary.som of ""Are We Fast Yet"" (MIT; LICENSES.md)."
Class {
	#name : #SomDictionary,
	#superclass : #IdentityObject,
	#instVars : [ #buckets, #size ],
	#category : 'AWFY-Core'
}

{ #category : #initialization }
SomDictionary >> initialize [
	buckets := Array new: 16.
	size := 0
]

{ #category : #private }
SomDictionary >> hash: key [
	| hash |
	key isNil ifTrue: [ ^ 0 ].
	hash := key customHash.
	^ hash bitXor: hash >> 16
]

{ #category : #private }
SomDictionary >> bucketIndex: hash [
	^ 1 + (buckets size - 1 bitAnd: hash)
]

{ #category : #private }
SomDictionary >> bucket: hash [
	^ buckets at: (self bucketIndex: hash)
]

{ #category : #accessing }
SomDictionary >> at: key [
	| hash var entry |
	hash := self hash: key.
	entry := self bucket: hash.
	[ entry notNil ] whileTrue: [
		(entry match: hash key: key) ifTrue: [ ^ entry value ].
		entry := entry next ].
	^ nil
]

{ #category : #testing }
SomDictionary >> containsKey: key [
	| hash var entry |
	hash := self hash: key.
	entry := self bucket: hash.
	[ entry notNil ] whileTrue: [
		(entry match: hash key: key) ifTrue: [ ^ true ].
		entry := entry next ].
	^ false
]

{ #category : #accessing }
SomDictionary >> at: key put: value [
	| hash i current |
	hash := self hash: key.
	i := self bucketIndex: hash.
	current := buckets at: i.
	current isNil
		ifTrue: [
			buckets at: i put: (self newEntry: key value: value hash: hash).
			size := size + 1 ]
		ifFalse: [ self insertBucketEntry: key value: value hash: hash head: current ].
	size > buckets size ifTrue: [ self resize ]
]

{ #category : #private }
SomDictionary >> newEntry: key value: value hash: hash [
	^ SomDictEntry new initialize: hash key: key value: value next: nil
]

{ #category : #private }
SomDictionary >> insertBucketEntry: key value: value hash: hash head: head [
	| var current |
	current := head.
	[ true ] whileTrue: [
		(current match: hash key: key) ifTrue: [
			current value: value.
			^ self ].
		current next isNil ifTrue: [
			size := size + 1.
			current next: (self newEntry: key value: value hash: hash).
			^ self ].
		current := current next ]
]

{ #category : #private }
SomDictionary >> resize [
	| oldStorage |
	oldStorage := buckets.
	buckets := Array new: oldStorage size * 2.
	self transferEntries: oldStorage
]

{ #category : #private }
SomDictionary >> transferEntries: oldStorage [
	1 to: oldStorage size do: [ :i |
		| current |
		current := oldStorage at: i.
		current notNil ifTrue: [
			oldStorage at: i put: nil.
			current next isNil
				ifTrue: [ buckets at: 1 + (current hash bitAnd: buckets size - 1) put: current ]
				ifFalse: [ self splitBucket: oldStorage bucket: i head: current ] ] ]
]

{ #category : #private }
SomDictionary >> splitBucket: oldStorage bucket: i head: head [
	"Divide the chain of bucket i between two buckets of the larger table."
	| var lowHead var lowTail var highHead var highTail var current |
	lowHead := nil.
	lowTail := nil.
	highHead := nil.
	highTail := nil.
	current := head.
	[ current notNil ] whileTrue: [
		(current hash bitAnd: oldStorage size) = 0
			ifTrue: [
				lowTail isNil
					ifTrue: [ lowHead := current ]
					ifFalse: [ lowTail next: current ].
				lowTail := current ]
			ifFalse: [
				highTail isNil
					ifTrue: [ highHead := current ]
					ifFalse: [ highTail next: current ].
				highTail := current ].
		current := current next ].
	lowTail notNil ifTrue: [
		lowTail next: nil.
		buckets at: i put: lowHead ].
	highTail notNil ifTrue: [
		highTail next: nil.
		buckets at: i + oldStorage size put: highHead ]
]

{ #category : #accessing }
SomDictionary >> size [
	^ size
]

{ #category : #removing }
SomDictionary >> removeAll [
	buckets := Array new: buckets size.
	size := 0
]
