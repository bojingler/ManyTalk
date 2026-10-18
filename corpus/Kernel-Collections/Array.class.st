"I am the fixed-size identity collection of arbitrary objects, an owned mutable object in the
allocation domain of my creator. A literal array #(1 2 3) is a read-only instance (ADR-004,
spec §19.11.4 immutable-content identity object): at:put: rejects the store with
ImmutableError, isReadOnly answers true, and copy answers the literal itself — a read-only
object is its own copy —, while copyFrom:to: and Array withAll: answer writable Arrays. Brace
arrays { a. b } compile to Array with:... sends and are writable; asReadOnlyCopy answers a
fresh read-only Array with the same elements (ADR-018 F.7), which crosses boundaries as a
literal array does, its elements validated one by one."
Class {
	#name : #Array,
	#superclass : #ArrayedCollection,
	#type : #variable,
	#category : 'Kernel-Collections'
}

{ #category : #accessing }
Array >> at: index [
	^ self basicAt: index
]

{ #category : #accessing }
Array >> at: index put: anObject [
	^ self basicAt: index put: anObject
]

{ #category : #testing }
Array >> isArray [
	^ true
]

{ #category : #converting }
Array >> asArray [
	^ self
]

{ #category : #printing }
Array >> printOn: aStream [
	aStream nextPut: $#.
	self printElementsOn: aStream
]

{ #category : #copying }
Array >> asReadOnlyCopy [
	"A fresh read-only identity Array (tag 1, like a literal array) holding the receiver's
	elements (ADR-018 F.7): isReadOnly answers true, at:put: fails with ImmutableError, copy
	answers it itself (Array withAll: makes a writable Array again), and every process may read
	it. It belongs to no ownership domain, so it crosses boundaries with its elements validated
	one by one: an Array of values and shareable objects becomes data a structured child, a
	future or a shared cell may hold — a parallelSort: slice, a value's field, a CapturePlan's
	facet (ADR-013 open question 4) —, while one holding a process-owned object is refused
	wherever it would cross, as that object is. The receiver is read with the caller's authority
	(OwnershipError before any effect); the copy is made in the caller's own region whatever
	allocation domain is selected."
	<primitive: #arrayAsReadOnlyCopy>
	^ self primitiveFailed
]
