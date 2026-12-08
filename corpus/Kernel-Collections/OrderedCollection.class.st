"I am a growable sequence of objects, kept in an Array with free room at both ends so that
addFirst: and addLast: are cheap. I am an owned identity object; making room replaces my internal
Array with a fresh one in the same allocation domain: of the same size while my elements fill at
most half of it, twice as large otherwise. So a collection used as a queue (addLast: and
removeFirst, as the Transcript service's buffer of recent output) keeps an array of at most four
times its largest size (capacity), however many elements have passed through it. Since slice
WS-L1c the positional protocol of ANSI's <OrderedCollection> is whole: add:after:, add:before:,
add:afterIndex:, addAll:beforeIndex: and its kin, addAllFirst:, addAllLast:, each moving the
elements after the insertion once (openGap:beforeIndex:), with removeAtIndex:, removeFirst: and
removeLast:. SortedCollection, my subclass, refuses every positional add."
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
	"Insert anObject before the element at index, from 1 to my size + 1; answer anObject (ANSI)."
	(index between: 1 and: self size + 1) ifFalse: [ ^ SubscriptOutOfBounds signalFor: index ].
	^ self insert: anObject beforeIndex: index
]

{ #category : #adding }
OrderedCollection >> add: newObject afterIndex: index [
	"Insert newObject after the element at index, from 0 to my size; answer newObject (ANSI)."
	^ self add: newObject beforeIndex: index + 1
]

{ #category : #adding }
OrderedCollection >> add: newObject after: oldObject [
	"Insert newObject after the first element = oldObject; answer newObject (ANSI). An Error when
	oldObject is not mine."
	^ self add: newObject beforeIndex: (self indexOfElement: oldObject) + 1
]

{ #category : #adding }
OrderedCollection >> add: newObject before: oldObject [
	"Insert newObject before the first element = oldObject; answer newObject (ANSI). An Error
	when oldObject is not mine."
	^ self add: newObject beforeIndex: (self indexOfElement: oldObject)
]

{ #category : #adding }
OrderedCollection >> addAll: newObjects beforeIndex: index [
	"Insert newObjects' elements, in their order, before the element at index, from 1 to my size
	+ 1, moving my elements once; answer newObjects (ANSI)."
	| incoming start |
	(index between: 1 and: self size + 1) ifFalse: [ ^ SubscriptOutOfBounds signalFor: index ].
	incoming := Array withAll: newObjects.
	self openGap: incoming size beforeIndex: index.
	start := firstIndex + index - 1.
	array replaceFrom: start to: start + incoming size - 1 with: incoming startingAt: 1.
	^ newObjects
]

{ #category : #adding }
OrderedCollection >> addAll: newObjects afterIndex: index [
	"Insert newObjects' elements, in their order, after the element at index, from 0 to my size;
	answer newObjects (ANSI)."
	^ self addAll: newObjects beforeIndex: index + 1
]

{ #category : #adding }
OrderedCollection >> addAll: newObjects after: oldObject [
	"Insert newObjects' elements, in their order, after the first element = oldObject; answer
	newObjects (ANSI). An Error when oldObject is not mine."
	^ self addAll: newObjects beforeIndex: (self indexOfElement: oldObject) + 1
]

{ #category : #adding }
OrderedCollection >> addAll: newObjects before: oldObject [
	"Insert newObjects' elements, in their order, before the first element = oldObject; answer
	newObjects (ANSI). An Error when oldObject is not mine."
	^ self addAll: newObjects beforeIndex: (self indexOfElement: oldObject)
]

{ #category : #adding }
OrderedCollection >> addAllFirst: newObjects [
	"Insert newObjects' elements, in their order, before my first; answer newObjects (ANSI)."
	^ self addAll: newObjects beforeIndex: 1
]

{ #category : #adding }
OrderedCollection >> addAllLast: newObjects [
	"Add newObjects' elements, in their order, after my last; answer newObjects (ANSI)."
	^ self addAll: newObjects beforeIndex: self size + 1
]

{ #category : #private }
OrderedCollection >> indexOfElement: anObject [
	"The index of the first element = anObject; an Error when there is none."
	^ self indexOf: anObject ifAbsent: [ self error: 'Object is not in the collection' ]
]

{ #category : #private }
OrderedCollection >> insert: anObject beforeIndex: index [
	"Store anObject before the element at index, which the caller keeps from 1 to my size + 1;
	answer anObject. SortedCollection's add: inserts through it."
	self openGap: 1 beforeIndex: index.
	^ array at: firstIndex + index - 1 put: anObject
]

{ #category : #private }
OrderedCollection >> openGap: count beforeIndex: index [
	"Room for count elements before the element at index (1 to my size + 1): the elements from
	index on move count places towards the end, the array replaced first when it lacks the room
	(makeRoomAtLast:). The gap's slots are the caller's to fill."
	lastIndex + count > array size ifTrue: [ self makeRoomAtLast: count ].
	lastIndex to: firstIndex + index - 1 by: -1 do: [ :i | array at: i + count put: (array at: i) ].
	lastIndex := lastIndex + count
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
	"Remove the element at index and answer it; the elements after it move one place towards the
	front."
	| object |
	object := self at: index.
	firstIndex + index - 1 to: lastIndex - 1 do: [ :i | array at: i put: (array at: i + 1) ].
	array at: lastIndex put: nil.
	lastIndex := lastIndex - 1.
	^ object
]

{ #category : #removing }
OrderedCollection >> removeAtIndex: index [
	"ANSI's name for removeIndex:."
	^ self removeIndex: index
]

{ #category : #removing }
OrderedCollection >> removeFirst: n [
	"Remove my first n elements and answer them as an Array in their order (Pharo's and
	VisualWorks'); SubscriptOutOfBounds, nothing removed, when I hold fewer."
	| removed |
	n > self size ifTrue: [ ^ SubscriptOutOfBounds signalFor: n ].
	removed := Array new: n.
	1 to: n do: [ :i | removed at: i put: self removeFirst ].
	^ removed
]

{ #category : #removing }
OrderedCollection >> removeLast: n [
	"Remove my last n elements and answer them as an Array in their order (Pharo's and
	VisualWorks'); SubscriptOutOfBounds, nothing removed, when I hold fewer."
	| removed |
	n > self size ifTrue: [ ^ SubscriptOutOfBounds signalFor: n ].
	removed := Array new: n.
	n to: 1 by: -1 do: [ :i | removed at: i put: self removeLast ].
	^ removed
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
	"The copy's own array: a shallow copy, an Array's copy being its shallow copy; the receiver's
	copy already made it inside its transaction when the receiver is shared (atomicCopy)."
	array := array shallowCopy
]

{ #category : #copying }
OrderedCollection >> deepCopySnapshotIn: copies [
	"I am a shared collection's snapshot (atomicCopy) or a part of one: my array is my own, my
	postCopy made it, so it is adopted — its elements replaced in place by their deep copies —
	rather than copied again; then my other slots (slice WS-K72, D178). An array the caller does
	not own — the original's, kept by a subclass's postCopy that did not send super's, or one
	allocated into a shared region the caller selected — is copied first, so that nothing is
	written into another's array."
	array isOwnedByCaller ifFalse: [ array := array copy ].
	array deepCopyAdoptedIn: copies.
	super deepCopySnapshotIn: copies
]

{ #category : #converting }
OrderedCollection >> asOrderedCollection [
	^ self
]

{ #category : #private }
OrderedCollection >> makeRoomAtLast [
	"The array is used up at its end: move the elements to the front of a fresh one (roomFor:)."
	self makeRoomAtLast: 1
]

{ #category : #private }
OrderedCollection >> makeRoomAtLast: count [
	"The array lacks count free slots at its end: move the elements to the front of a fresh one,
	of roomFor:'s size, or twice the elements and count when that is too small (an insertion of
	many at once)."
	| newArray size var capacity |
	size := self size.
	capacity := self roomFor: size.
	capacity < (size + count) ifTrue: [ capacity := size + count * 2 ].
	newArray := Array new: capacity.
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
