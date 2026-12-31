"A list that grows, in an Array: its elements stand at first to last - 1. Reading beyond the array answers nil.
Ported from Core/Vector.som of ""Are We Fast Yet"" (MIT; LICENSES.md)."
Class {
	#name : #SomVector,
	#superclass : #IdentityObject,
	#instVars : [ #first, #last, #storage ],
	#category : 'AWFY-Core'
}

{ #category : #'instance creation' }
SomVector class >> new [
	^ self new: 0
]

{ #category : #'instance creation' }
SomVector class >> new: initialSize [
	^ self basicNew initialize: initialSize
]

{ #category : #'instance creation' }
SomVector class >> with: element [
	| newVector |
	newVector := self new: 1.
	newVector append: element.
	^ newVector
]

{ #category : #initialization }
SomVector >> initialize: size [
	first := 1.
	last := 1.
	size = 0 ifFalse: [ storage := Array new: size ]
]

{ #category : #accessing }
SomVector >> at: index [
	(storage == nil or: [ index > storage size ]) ifTrue: [ ^ nil ].
	^ storage at: index
]

{ #category : #accessing }
SomVector >> at: index put: value [
	storage == nil
		ifTrue: [ storage := Array new: (index max: 10) ]
		ifFalse: [
			index > storage size ifTrue: [
				| var newLength newStorage |
				newLength := storage size.
				[ newLength < index ] whileTrue: [ newLength := newLength * 2 ].
				newStorage := Array new: newLength.
				1 to: storage size do: [ :i | newStorage at: i put: (storage at: i) ].
				storage := newStorage ] ].
	storage at: index put: value.
	last < (index + 1) ifTrue: [ last := index + 1 ]
]

{ #category : #adding }
SomVector >> append: element [
	storage == nil
		ifTrue: [ storage := Array new: 10 ]
		ifFalse: [
			last > storage size ifTrue: [
				| newStorage |
				newStorage := Array new: 2 * storage size.
				1 to: storage size do: [ :i | newStorage at: i put: (storage at: i) ].
				storage := newStorage ] ].
	storage at: last put: element.
	last := last + 1
]

{ #category : #testing }
SomVector >> isEmpty [
	^ last = first
]

{ #category : #accessing }
SomVector >> size [
	^ last - first
]

{ #category : #accessing }
SomVector >> capacity [
	^ storage == nil ifTrue: [ 0 ] ifFalse: [ storage size ]
]

{ #category : #enumerating }
SomVector >> forEach: aBlock [
	first to: last - 1 do: [ :i | aBlock value: (storage at: i) ]
]

{ #category : #enumerating }
SomVector >> hasSome: aBlock [
	first to: last - 1 do: [ :i | (aBlock value: (storage at: i)) ifTrue: [ ^ true ] ].
	^ false
]

{ #category : #removing }
SomVector >> removeFirst [
	self isEmpty ifTrue: [ ^ nil ].
	first := first + 1.
	^ storage at: first - 1
]

{ #category : #removing }
SomVector >> removeAll [
	first := 1.
	last := 1.
	storage == nil ifFalse: [ storage := Array new: storage size ]
]

{ #category : #removing }
SomVector >> remove: anObject [
	"Remove anObject wherever it stands. Answer whether it was there."
	| newArray var newLast var found |
	(storage == nil or: [ self isEmpty ]) ifTrue: [ ^ false ].
	newArray := Array new: self capacity.
	newLast := 1.
	found := false.
	self forEach: [ :each |
		each == anObject
			ifTrue: [ found := true ]
			ifFalse: [
				newArray at: newLast put: each.
				newLast := newLast + 1 ] ].
	storage := newArray.
	last := newLast.
	first := 1.
	^ found
]

{ #category : #sorting }
SomVector >> sort: aBlock [
	"Sort me so that aBlock is true of each element and the next one."
	self size > 0 ifTrue: [ self sort: first to: last - 1 with: aBlock ]
]

{ #category : #sorting }
SomVector >> sort: i to: j with: sortBlock [
	"Sort the elements i to j of my storage: quicksort, with the median of three. The prefix d means the element at
	that index."
	| var di var dij var dj var temporary ij var k var l n |
	n := j + 1 - i.
	n <= 1 ifTrue: [ ^ self ].
	di := storage at: i.
	dj := storage at: j.
	(sortBlock value: di value: dj) ifFalse: [
		storage swap: i with: j.
		temporary := di.
		di := dj.
		dj := temporary ].
	n > 2 ifFalse: [ ^ self ].
	ij := (i + j) // 2.
	dij := storage at: ij.
	(sortBlock value: di value: dij)
		ifTrue: [
			(sortBlock value: dij value: dj) ifFalse: [
				storage swap: j with: ij.
				dij := dj ] ]
		ifFalse: [
			storage swap: i with: ij.
			dij := di ].
	n > 3 ifFalse: [ ^ self ].
	"Find k > i and l < j such that dk, dij and dl are in reverse order, and swap k and l, until the two pass each
	other."
	k := i.
	l := j.
	[
		[ l := l - 1. k <= l and: [ sortBlock value: dij value: (storage at: l) ] ] whileTrue.
		[ k := k + 1. k <= l and: [ sortBlock value: (storage at: k) value: dij ] ] whileTrue.
		k <= l ] whileTrue: [ storage swap: k with: l ].
	self sort: i to: l with: sortBlock.
	self sort: k to: j with: sortBlock
]
