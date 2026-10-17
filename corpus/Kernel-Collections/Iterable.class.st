"I am the abstract identity-branch root of everything that can supply its elements to a block:
the owned collections (Collection) and the streams (Stream). ADR-010 defines the contract I
state here; ValueSequence is its value-branch root and implements the same protocol method by
method, because the specification puts every object in exactly one branch (§1) and no class can
be the superclass of both an identity collection and a value sequence.

The contract. An Iterable supplies its elements one at a time to a block, evaluated in the
enumerating process under that process's authority; enumeration never shares or transfers
elements. do: is the only required method; every derived method here (do:separatedBy:,
detect:, detect:ifNone:, inject:into:, anySatisfy:, allSatisfy:, noneSatisfy:, count:,
includes:) is written in terms of do: and inherits its effects (§30.1): a pure do: makes them
pure, an immutable read makes them immutable reads, a do: that moves a stream's position makes
them consuming. Enumeration may consume the receiver's input, so repeating it is not guaranteed
to supply the same elements, or any. Repeatability comes in three tiers: a value sequence is
pure and always repeatable; an owned collection is an immutable read of the receiver,
repeatable while it is not mutated; a stream mutates its own position and is not repeatable. A
client that needs repetition asks for a collection (isCollection) or materialises one (asArray,
upToEnd).

Not part of the contract, and therefore defined on Collection and below: size, isEmpty,
notEmpty, random access, add: and remove:, readStream, and the parallel protocols of §33.2. The
kind-preserving collect:, select: and reject: are abstract here: collections answer collections
of their species, streams answer lazy read-only streams over the source. isIterable answers true
for me and false for every other object (Object >> isIterable); the put-only WriteStream opts
out. Each subclass states the effect category of its do: in its class comment."
Class {
	#name : #Iterable,
	#superclass : #IdentityObject,
	#category : 'Kernel-Collections'
}

{ #category : #enumerating }
Iterable >> do: aBlock [
	"Evaluate aBlock with each of my elements in turn. The only required method of the
	contract; the subclass states its effect category."
	self subclassResponsibility
]

{ #category : #enumerating }
Iterable >> do: aBlock separatedBy: separatorBlock [
	"Evaluate aBlock with each element and separatorBlock between consecutive elements.
	Effects: those of do:."
	| var first |
	first := true.
	self do: [ :each |
		first ifTrue: [ first := false ] ifFalse: [ separatorBlock value ].
		aBlock value: each ]
]

{ #category : #enumerating }
Iterable >> detect: aBlock [
	"The first element for which aBlock answers true; an Error when there is none. Stops at
	the match: a stream stays positioned after it."
	^ self detect: aBlock ifNone: [ self error: 'Element not found' ]
]

{ #category : #enumerating }
Iterable >> detect: aBlock ifNone: exceptionBlock [
	"The first element for which aBlock answers true, or the value of exceptionBlock. Stops at
	the match: a stream stays positioned after it."
	self do: [ :each | (aBlock value: each) ifTrue: [ ^ each ] ].
	^ exceptionBlock value
]

{ #category : #enumerating }
Iterable >> inject: initialValue into: aBlock [
	"The fold of my elements: aBlock is evaluated with the running value (initialValue first)
	and each element in turn, and the last running value is answered."
	| var accumulator |
	accumulator := initialValue.
	self do: [ :each | accumulator := aBlock value: accumulator value: each ].
	^ accumulator
]

{ #category : #enumerating }
Iterable >> anySatisfy: aBlock [
	"Whether aBlock answers true for at least one element; stops at the first."
	self do: [ :each | (aBlock value: each) ifTrue: [ ^ true ] ].
	^ false
]

{ #category : #enumerating }
Iterable >> allSatisfy: aBlock [
	"Whether aBlock answers true for every element (vacuously when there is none); stops at
	the first false."
	self do: [ :each | (aBlock value: each) ifFalse: [ ^ false ] ].
	^ true
]

{ #category : #enumerating }
Iterable >> noneSatisfy: aBlock [
	"Whether aBlock answers false for every element (vacuously when there is none); stops at
	the first true."
	self do: [ :each | (aBlock value: each) ifTrue: [ ^ false ] ].
	^ true
]

{ #category : #enumerating }
Iterable >> count: aBlock [
	"The number of elements for which aBlock answers true."
	^ self inject: 0 into: [ :sum :each | (aBlock value: each) ifTrue: [ sum + 1 ] ifFalse: [ sum ] ]
]

{ #category : #enumerating }
Iterable >> collect: aBlock [
	"An iterable of my kind holding aBlock's result for each element: a collection of my
	species for a collection, a lazy stream pulling from me for a stream."
	self subclassResponsibility
]

{ #category : #enumerating }
Iterable >> select: aBlock [
	"An iterable of my kind holding the elements for which aBlock answers true: a collection
	of my species for a collection, a lazy stream pulling from me for a stream."
	self subclassResponsibility
]

{ #category : #enumerating }
Iterable >> reject: aBlock [
	"An iterable of my kind holding the elements for which aBlock answers false: select: with
	the negated block."
	^ self select: [ :each | (aBlock value: each) not ]
]

{ #category : #testing }
Iterable >> includes: anObject [
	"Whether some element is = anObject; stops at the first. The hashed collections override
	this with a lookup, the sequences with indexOf:."
	^ self anySatisfy: [ :each | each = anObject ]
]

{ #category : #testing }
Iterable >> isIterable [
	^ true
]

{ #category : #testing }
Iterable >> isCollection [
	^ false
]

{ #category : #testing }
Iterable >> isStream [
	^ false
]
