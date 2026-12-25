"Fixture of ExportProjectionTest (ADR-016 §3): an identity object whose projection declares small
limits, so that truncation is observable: #depth 2 (an object three levels down is described by
its class name only), #bytes 11 (three small integers take three, and the text is cut on a character
boundary to the rest) and #sequenceLength 3 (a collection lists its first three elements and its
size). ProjectionNodeBudgetFixture declares a
#nodes limit."
Class {
	#name : #ProjectionBoundedFixture,
	#superclass : #IdentityObject,
	#instVars : [ 'text', 'items', 'next' ],
	#exportProjection : { #fields : { #items : #projection, #text : #immutableText, #next : #projection }, #limits : { #depth : 2, #bytes : 11, #sequenceLength : 3 } },
	#category : 'Kernel-Tests'
}

{ #category : #'instance creation' }
ProjectionBoundedFixture class >> text: aString items: aCollection next: anObject [
	^ self new setText: aString items: aCollection next: anObject
]

{ #category : #initialization }
ProjectionBoundedFixture >> setText: aString items: aCollection next: anObject [
	text := aString.
	items := aCollection.
	next := anObject
]
