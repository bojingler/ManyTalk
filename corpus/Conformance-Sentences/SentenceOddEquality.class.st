"A fixture of SentenceTest's subclasses: an object whose = answers no Boolean."
Class {
	#name : #SentenceOddEquality,
	#superclass : #IdentityObject,
	#category : 'Conformance-Sentences'
}

{ #category : #accessing }
SentenceOddEquality >> hash [
	^ 1
]

{ #category : #comparing }
SentenceOddEquality >> = anObject [
	^ 7
]
