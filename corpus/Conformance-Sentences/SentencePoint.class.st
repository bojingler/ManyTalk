"A fixture of SentenceTest's subclasses: a value with a key and a note beside it."
Class {
	#name : #SentencePoint,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #x, #y, #note ],
	#equalityKey : [ #x, #y ],
	#category : 'Conformance-Sentences'
}

{ #category : #accessing }
SentencePoint class >> x: a y: b note: c [
	^ self basicNew setX: a y: b note: c; complete
]

{ #category : #accessing }
SentencePoint >> setX: a y: b note: c [
	x := a. y := b. note := c
]

{ #category : #accessing }
SentencePoint >> x [
	^ x
]

{ #category : #accessing }
SentencePoint >> x: a [
	x := a
]

{ #category : #accessing }
SentencePoint >> note [
	^ note
]
