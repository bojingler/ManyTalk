"I am the abstract root of the streams, under Iterable (ADR-010 Decision 4): a source of
elements read one at a time with next and atEnd, the two required methods of a readable
stream. My do: supplies the remaining elements until atEnd (the ANSI gettable-stream do:), so
the derived protocol inherited from Iterable consumes the receiver: detect: stops after the
match and leaves the stream positioned there, includes: reads until the element is found, and
a second do: supplies nothing. This is the third repeatability tier of the contract. The effect
of every reading method is a mutation of my own position, process-owned state, never an
external effect (§30.1). Streams are owned identity objects of the process that created them
and are not boundary-shareable.

The read protocol built on next, atEnd and peek (upToEnd, upTo:, next:, skip:, peekFor:,
skipSeparators, contents) is defined here once; PositionableStream adds positioning over an
indexable sequence and overrides what it can do faster by copying. collect: and select: answer
lazy read-only streams (CollectStream, SelectStream) that pull from me only as they are read and
allocate no intermediate collection; reject: is select: with the negated block (Iterable).
Materialised results (upToEnd, upTo:, next:) are sequences built by contentsSpecies, Array
unless a subclass knows the kind of its elements. size, isEmpty and notEmpty are collection
protocol, not stream protocol: a client that needs them materialises with upToEnd."
Class {
	#name : #Stream,
	#superclass : #Iterable,
	#category : 'Kernel-Text'
}

{ #category : #reading }
Stream >> next [
	"The next element, consumed, or nil at the end. Required."
	self subclassResponsibility
]

{ #category : #reading }
Stream >> peek [
	"The next element without consuming it, or nil at the end."
	self subclassResponsibility
]

{ #category : #testing }
Stream >> atEnd [
	"Whether no element remains. Required."
	self subclassResponsibility
]

{ #category : #reading }
Stream >> next: anInteger [
	"The next anInteger elements (fewer at the end), consumed, as a new sequence built by
	contentsSpecies."
	| elements |
	elements := OrderedCollection new.
	1 to: anInteger do: [ :index | self atEnd ifFalse: [ elements add: self next ] ].
	^ self contentsSpecies withAll: elements
]

{ #category : #reading }
Stream >> skip: anInteger [
	"Consume the next anInteger elements, fewer at the end. Forward only here; a
	PositionableStream also moves backwards."
	1 to: anInteger do: [ :index | self atEnd ifFalse: [ self next ] ]
]

{ #category : #reading }
Stream >> peekFor: anObject [
	"Whether the next element is = anObject; consume it if so, leave it otherwise."
	(self atEnd not and: [ self peek = anObject ]) ifTrue: [ self next. ^ true ].
	^ false
]

{ #category : #reading }
Stream >> upTo: anObject [
	"The elements up to but excluding the next element = anObject, which is consumed too; the
	rest of the stream when it does not occur. A new sequence built by contentsSpecies."
	| elements var element |
	elements := OrderedCollection new.
	[ self atEnd ] whileFalse: [
		element := self next.
		element = anObject ifTrue: [ ^ self contentsSpecies withAll: elements ].
		elements add: element ].
	^ self contentsSpecies withAll: elements
]

{ #category : #reading }
Stream >> upToEnd [
	"All remaining elements, consumed, as a new sequence built by contentsSpecies: the way to
	materialise a lazy stream (ADR-010)."
	| elements |
	elements := OrderedCollection new.
	[ self atEnd ] whileFalse: [ elements add: self next ].
	^ self contentsSpecies withAll: elements
]

{ #category : #reading }
Stream >> contents [
	"The remaining elements, materialised and consumed: upToEnd. PositionableStream overrides
	this with the whole underlying sequence, which does not move its position."
	^ self upToEnd
]

{ #category : #reading }
Stream >> skipSeparators [
	"Consume the leading separator Characters."
	[ self atEnd not and: [ self peek isSeparator ] ] whileTrue: [ self next ]
]

{ #category : #accessing }
Stream >> contentsSpecies [
	"The class whose withAll: builds the sequences upToEnd, upTo: and next: answer; Array
	unless a subclass knows the kind of its elements."
	^ Array
]

{ #category : #enumerating }
Stream >> do: aBlock [
	"Evaluate aBlock with each remaining element, consuming them all: the ANSI gettable-stream
	do:. Leaves me at the end, so a second do: supplies nothing (ADR-010, tier 3)."
	[ self atEnd ] whileFalse: [ aBlock value: self next ]
]

{ #category : #enumerating }
Stream >> collect: aBlock [
	"A lazy read-only stream of aBlock's results for my remaining elements, pulling from me as
	it is read; nothing is read now and no collection is allocated (ADR-010)."
	^ CollectStream on: self collect: aBlock
]

{ #category : #enumerating }
Stream >> select: aBlock [
	"A lazy read-only stream of my remaining elements for which aBlock answers true, pulling
	from me as it is read; nothing is read now and no collection is allocated (ADR-010)."
	^ SelectStream on: self select: aBlock
]

{ #category : #testing }
Stream >> isStream [
	^ true
]
