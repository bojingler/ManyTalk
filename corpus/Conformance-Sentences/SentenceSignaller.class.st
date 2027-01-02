"A fixture of SentenceTest's subclasses: an exception whose default action signals another."
Class {
	#name : #SentenceSignaller,
	#superclass : #Exception,
	#category : 'Conformance-Sentences'
}

{ #category : #accessing }
SentenceSignaller >> isResumable [
	^ true
]

{ #category : #accessing }
SentenceSignaller >> defaultAction [
	^ { #acted. SentenceResumable new signal }
]
