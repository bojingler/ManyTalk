"A fixture of SentenceTest's subclasses: an object that is equal to everything and counts how often it is asked."
Class {
	#name : #SentenceWrapper,
	#superclass : #IdentityObject,
	#classVars : [ 'var Count' ],
	#category : 'Conformance-Sentences'
}

{ #category : #accessing }
SentenceWrapper class >> initialize [
	Count := 0
]

{ #category : #accessing }
SentenceWrapper class >> count [
	^ Count
]

{ #category : #accessing }
SentenceWrapper class >> reset [
	Count := 0
]

{ #category : #accessing }
SentenceWrapper >> hash [
	^ 1
]

{ #category : #accessing }
SentenceWrapper >> superNotEqual: x [
	^ super ~= x
]

{ #category : #accessing }
SentenceWrapper >> superEqual: x [
	^ super = x
]

{ #category : #accessing }
SentenceWrapper >> superSame: x [
	^ { super == x. super ~~ x. super identityHash = self identityHash }
]

{ #category : #comparing }
SentenceWrapper >> = anObject [
	Count := Count + 1.
	^ true
]
