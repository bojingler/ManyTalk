"Fixture of ByteCopyTest: a collection that says it has three elements, supplies two, and keeps the block of its enumeration, to evaluate it once more when the enumeration has ended."
Class {
	#name : #ByteArrayFillFixture,
	#superclass : #IdentityObject,
	#instVars : [ 'block' ],
	#category : 'Kernel-Tests'
}

{ #category : #accessing }
ByteArrayFillFixture >> size [
	^ 3
]

{ #category : #enumerating }
ByteArrayFillFixture >> do: aBlock [
	block := aBlock.
	aBlock value: 7.
	aBlock value: 8
]

{ #category : #enumerating }
ByteArrayFillFixture >> again: aByte [
	^ block value: aByte
]
