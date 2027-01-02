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

{ #category : #private }
Stream class >> newHolding: aBlock [
	"A new one of me, which keeps aBlock. An ordinary block belongs to its process and lies in no shared region, so what holds one
	doesn't either, whatever is selected: it goes to the process's working domain (§4.14.5)."
	^ (Behavior classOf: aBlock) == SafeCallable
		ifTrue: [ self basicNew ]
		ifFalse: [ AllocationDomain workingDuring: [ self basicNew ] ]
]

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
Stream >> nextLine [
	"The elements up to the next line end — a carriage return, a line feed or the two together —,
	which is consumed and not answered; the rest when no line end follows; nil at the end
	(Pharo's). A new sequence built by contentsSpecies."
	| elements var element |
	self atEnd ifTrue: [ ^ nil ].
	elements := OrderedCollection new.
	[ self atEnd ] whileFalse: [
		element := self next.
		element = Character lf ifTrue: [ ^ self contentsSpecies withAll: elements ].
		element = Character cr ifTrue: [
			self peekFor: Character lf.
			^ self contentsSpecies withAll: elements ].
		elements add: element ].
	^ self contentsSpecies withAll: elements
]

{ #category : #reading }
Stream >> nextMatchFor: anObject [
	"Consume the next element and answer whether it is = anObject (ANSI)."
	^ self next = anObject
]

{ #category : #reading }
Stream >> skipTo: anObject [
	"Consume the elements up to and including the next one = anObject and answer true, or all of
	them and answer false when none is (ANSI)."
	[ self atEnd ] whileFalse: [ self next = anObject ifTrue: [ ^ true ] ].
	^ false
]

{ #category : #reading }
Stream >> upToAll: aSubCollection [
	"The elements up to but excluding the next occurrence of aSubCollection's elements in a row,
	which are consumed too; the rest of the stream when they do not occur; none for an empty
	aSubCollection (Pharo's). A new sequence built by contentsSpecies."
	| elements |
	elements := OrderedCollection new.
	aSubCollection isEmpty ifTrue: [ ^ self contentsSpecies withAll: elements ].
	[ self atEnd ] whileFalse: [
		elements addLast: self next.
		(self buffer: elements endsWith: aSubCollection) ifTrue: [
			aSubCollection size timesRepeat: [ elements removeLast ].
			^ self contentsSpecies withAll: elements ] ].
	^ self contentsSpecies withAll: elements
]

{ #category : #private }
Stream >> buffer: elements endsWith: aSubCollection [
	"Whether the OrderedCollection elements ends with aSubCollection's elements."
	| offset |
	offset := elements size - aSubCollection size.
	offset < 0 ifTrue: [ ^ false ].
	1 to: aSubCollection size do: [ :index |
		(elements at: offset + index) = (aSubCollection at: index) ifFalse: [ ^ false ] ].
	^ true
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
