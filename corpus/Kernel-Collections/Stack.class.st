"I am a last-in, first-out stack (Pharo's Stack): push: puts an element on top, pop removes and
answers the top one, top answers it and leaves it; pop and top signal an Error when I am empty.
do: supplies my elements from the top down, as Pharo's does; add: puts an element at the bottom
— Pharo's Stack is a LinkedList, whose add: appends —, so that withAll: and collect: keep the
order do: supplies (Stack withAll: #(1 2 3) has 1 on top). Two of us are equal when we have one class
and equal elements in the same order, from the top down, as two OrderedCollections are (Pharo's).

I am an owned identity collection (D168; slice WS-L1c) over an OrderedCollection whose first
element is my top, so that push: and pop take constant time. Every update is a store into my own
storage: inside a transaction it is the attempt's, rolled back when the attempt aborts (§17.4)."
Class {
	#name : #Stack,
	#superclass : #Collection,
	#instVars : [ 'elements' ],
	#category : 'Kernel-Collections'
}

{ #category : #initialization }
Stack >> initialize [
	elements := OrderedCollection new
]

{ #category : #accessing }
Stack >> push: anObject [
	"Put anObject on top; answer it."
	^ elements addFirst: anObject
]

{ #category : #accessing }
Stack >> pop [
	"Remove the top element and answer it; an Error when I am empty."
	self isEmpty ifTrue: [ ^ self error: 'Stack is empty' ].
	^ elements removeFirst
]

{ #category : #accessing }
Stack >> top [
	"The top element, left in place; an Error when I am empty."
	self isEmpty ifTrue: [ ^ self error: 'Stack is empty' ].
	^ elements first
]

{ #category : #accessing }
Stack >> size [
	^ elements size
]

{ #category : #testing }
Stack >> isEmpty [
	^ elements isEmpty
]

{ #category : #adding }
Stack >> add: anObject [
	"Put anObject at the bottom (Pharo's, whose Stack is a LinkedList); answer it. push: puts it
	on top."
	^ elements addLast: anObject
]

{ #category : #removing }
Stack >> remove: anObject ifAbsent: exceptionBlock [
	"Remove the topmost element = anObject and answer it, or the value of exceptionBlock."
	^ elements remove: anObject ifAbsent: exceptionBlock
]

{ #category : #comparing }
Stack >> = aStack [
	"Same class and = elements from the top down (Pharo's)."
	| var index |
	self == aStack ifTrue: [ ^ true ].
	self class == aStack class ifFalse: [ ^ false ].
	elements size = aStack size ifFalse: [ ^ false ].
	index := 0.
	aStack do: [ :each |
		index := index + 1.
		(elements at: index) = each ifFalse: [ ^ false ] ].
	^ true
]

{ #category : #comparing }
Stack >> hash [
	^ elements hash
]

{ #category : #enumerating }
Stack >> do: aBlock [
	"aBlock with my elements from the top down. An immutable read of the receiver."
	elements do: aBlock
]

{ #category : #copying }
Stack >> postCopy [
	elements := elements copy
]
