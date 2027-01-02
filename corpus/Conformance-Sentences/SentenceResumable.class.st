"A fixture of SentenceTest's subclasses: an exception that is resumable, or as its flag says."
Class {
	#name : #SentenceResumable,
	#superclass : #Exception,
	#instVars : [ 'flag' ],
	#category : 'Conformance-Sentences'
}

{ #category : #accessing }
SentenceResumable >> flag: anObject [
	flag := anObject
]

{ #category : #accessing }
SentenceResumable >> isResumable [
	^ flag isNil ifTrue: [ true ] ifFalse: [ flag isBlock ifTrue: [ flag value ] ifFalse: [ flag ] ]
]

{ #category : #accessing }
SentenceResumable >> defaultAction [
	^ #default
]
