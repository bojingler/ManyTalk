"I am a growable sequence of objects, kept in an Array with free room at both ends so that
addFirst: and addLast: are cheap. I am an owned identity object; making room replaces my internal
Array with a fresh one in the same allocation domain: of the same size while my elements fill at
most half of it, twice as large otherwise. So a collection used as a queue (addLast: and
removeFirst, as the Transcript service's buffer of recent output) keeps an array of at most four
times its largest size (capacity), however many elements have passed through it."
Class {
	#name : #OrderedCollection,
	#superclass : #SequenceableCollection,
	#instVars : [ 'array', 'firstIndex', 'lastIndex' ],
	#category : 'Kernel-Collections'
}

{ #category : #'instance creation' }
OrderedCollection class >> new [
	^ self new: 8
]

{ #category : #'instance creation' }
OrderedCollection class >> new: capacity [
	^ self basicNew setCapacity: (capacity max: 4)
]

{ #category : #initialization }
OrderedCollection >> setCapacity: capacity [
	array := Array new: capacity.
	firstIndex := capacity // 3 + 1.
	lastIndex := firstIndex - 1
]

{ #category : #accessing }
OrderedCollection >> size [
	^ lastIndex - firstIndex + 1
]

{ #category : #accessing }
OrderedCollection >> capacity [
	"How many elements my internal Array holds, used and free: the room I have before I must
	make more (see the class comment)."
	^ array size
]

{ #category : #accessing }
OrderedCollection >> at: index [
	(index between: 1 and: self size) ifFalse: [ ^ SubscriptOutOfBounds signalFor: index ].
	^ array at: firstIndex + index - 1
]

{ #category : #accessing }
OrderedCollection >> at: index put: anObject [
	(index between: 1 and: self size) ifFalse: [ ^ SubscriptOutOfBounds signalFor: index ].
	^ array at: firstIndex + index - 1 put: anObject
]

{ #category : #adding }
OrderedCollection >> add: anObject [
	^ self addLast: anObject
]

{ #category : #adding }
OrderedCollection >> addLast: anObject [
	lastIndex = array size ifTrue: [ self makeRoomAtLast ].
	lastIndex := lastIndex + 1.
	^ array at: lastIndex put: anObject
]

{ #category : #adding }
OrderedCollection >> addFirst: anObject [
	firstIndex = 1 ifTrue: [ self makeRoomAtFirst ].
	firstIndex := firstIndex - 1.
	^ array at: firstIndex put: anObject
]

{ #category : #adding }
OrderedCollection >> add: anObject beforeIndex: index [
	| size |
	size := self size.
	(index between: 1 and: size + 1) ifFalse: [ ^ SubscriptOutOfBounds signalFor: index ].
	self addLast: anObject.
	size to: index by: -1 do: [ :i | self at: i + 1 put: (self at: i) ].
	^ self at: index put: anObject
]

{ #category : #removing }
OrderedCollection >> removeFirst [
	| object |
	self isEmpty ifTrue: [ ^ self error: 'Collection is empty' ].
	object := array at: firstIndex.
	array at: firstIndex put: nil.
	firstIndex := firstIndex + 1.
	^ object
]

{ #category : #removing }
OrderedCollection >> removeLast [
	| object |
	self isEmpty ifTrue: [ ^ self error: 'Collection is empty' ].
	object := array at: lastIndex.
	array at: lastIndex put: nil.
	lastIndex := lastIndex - 1.
	^ object
]

{ #category : #removing }
OrderedCollection >> removeIndex: index [
	| object |
	object := self at: index.
	index to: self size - 1 do: [ :i | self at: i put: (self at: i + 1) ].
	array at: lastIndex put: nil.
	lastIndex := lastIndex - 1.
	^ object
]

{ #category : #removing }
OrderedCollection >> remove: anObject ifAbsent: aBlock [
	| index |
	index := self indexOf: anObject ifAbsent: [ ^ aBlock value ].
	^ self removeIndex: index
]

{ #category : #removing }
OrderedCollection >> removeAll [
	self setCapacity: array size
]

{ #category : #enumerating }
OrderedCollection >> do: aBlock [
	firstIndex to: lastIndex do: [ :index | aBlock value: (array at: index) ]
]

{ #category : #enumerating }
OrderedCollection >> collect: aBlock [
	| result |
	result := self species new: self size.
	self do: [ :each | result addLast: (aBlock value: each) ].
	^ result
]

{ #category : #copying }
OrderedCollection >> , aCollection [
	^ self copy addAll: aCollection; yourself
]

{ #category : #copying }
OrderedCollection >> copyFrom: start to: stop [
	| result |
	result := self species new: (stop - start + 1 max: 0).
	start to: stop do: [ :index | result addLast: (self at: index) ].
	^ result
]

{ #category : #copying }
OrderedCollection >> reversed [
	| result |
	result := self species new: self size.
	self reverseDo: [ :each | result addLast: each ].
	^ result
]

{ #category : #copying }
OrderedCollection >> postCopy [
	array := array copy
]

{ #category : #converting }
OrderedCollection >> asOrderedCollection [
	^ self
]

{ #category : #private }
OrderedCollection >> makeRoomAtLast [
	"The array is used up at its end: move the elements to the front of a fresh one (roomFor:)."
	| newArray size |
	size := self size.
	newArray := Array new: (self roomFor: size).
	newArray replaceFrom: 1 to: size with: array startingAt: firstIndex.
	array := newArray.
	firstIndex := 1.
	lastIndex := size
]

{ #category : #private }
OrderedCollection >> makeRoomAtFirst [
	"The array is used up at its front: move the elements to the middle of a fresh one (roomFor:)."
	| newArray size offset |
	size := self size.
	newArray := Array new: (self roomFor: size).
	offset := newArray size - size // 2.
	newArray replaceFrom: offset + 1 to: offset + size with: array startingAt: firstIndex.
	array := newArray.
	firstIndex := offset + 1.
	lastIndex := offset + size
]

{ #category : #private }
OrderedCollection >> roomFor: size [
	"The size of the Array that replaces a used-up one holding size elements: the same while they
	fill at most half of it — the free half is at the other end, freed by removeFirst or
	removeLast — and twice as large otherwise, at least 8. Doubling whenever an end was reached
	made a queue's array grow with every element that ever passed through it. Either way the
	free room after the copy is at least half the elements, so the copying stays amortized
	constant per addition."
	size * 2 <= array size ifTrue: [ ^ array size max: 8 ].
	^ array size * 2 max: 8
]
