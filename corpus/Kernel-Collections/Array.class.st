"I am the fixed-size identity collection of arbitrary objects, an owned mutable object in the
allocation domain of my creator. An array literal #(1 2 3) is no instance of mine but a
LiteralArray, a completed value (spec §1.11; ADR-042), and equals none of my instances: write
#(1 2 3) asArray, or { 1. 2. 3 }, where an Array is wanted, and asLiteralArray for the way back.
Brace arrays { a. b } compile to Array with:... sends and are writable; asReadOnlyCopy answers a
fresh read-only Array with the same elements (ADR-018 F.7), an identity object that
crosses boundaries, its elements validated one by one. Its copy is a writable Array again (§28.2)."
Class {
	#name : #Array,
	#superclass : #ArrayedCollection,
	#type : #variable,
	#category : 'Kernel-Collections'
}

{ #category : #accessing }
Array >> at: index [
	"The element at index, which the primitive answers wherever basicAt: would at once. Everything
	else an access can come to, basicAt: says."
	<primitive: #elementAt>
	^ self basicAt: index
]

{ #category : #accessing }
Array >> at: index put: anObject [
	"The primitive stores wherever basicAt:put: would at once (see at:)."
	<primitive: #elementAtPut>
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
	"A fresh read-only identity Array (tag 1) holding the receiver's
	elements (ADR-018 F.7): isReadOnly answers true, at:put: fails with ImmutableError, its
	copy is a writable Array of the process that copies, and every process may read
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
