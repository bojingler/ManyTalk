"A fixture of SentenceTest's subclasses: an exception that is not resumable."
Class {
	#name : #SentencePlainException,
	#superclass : #Exception,
	#category : 'Conformance-Sentences'
}

{ #category : #accessing }
SentencePlainException >> isResumable [
	^ false
]

{ #category : #accessing }
SentencePlainException >> defaultAction [
	^ #default
]
