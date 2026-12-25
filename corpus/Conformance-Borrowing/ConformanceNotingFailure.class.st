"Fixture (F-34.3-256, F-34.3-529, F-34.3-530; spec §4.14.5 'Exceptions'): a failure whose
constructor allocates an object besides it. The exception is execution-bound whatever domain is
selected; the Array of notes is an ordinary allocation and follows the selection."
Class {
	#name : #ConformanceNotingFailure,
	#superclass : #Error,
	#instVars : [ 'subject', 'notes' ],
	#escapeSchema : { #tag : #ConformanceNotingFailure, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil, #subject : nil, #notes : nil } },
	#category : 'Conformance-Borrowing'
}

{ #category : #'instance creation' }
ConformanceNotingFailure class >> about: anObject [
	"A failure about anObject, with an Array for its notes."
	^ self new setSubject: anObject notes: (Array new: 2)
]

{ #category : #initialization }
ConformanceNotingFailure >> setSubject: anObject notes: anArray [
	subject := anObject.
	notes := anArray
]

{ #category : #accessing }
ConformanceNotingFailure >> subject [
	^ subject
]

{ #category : #accessing }
ConformanceNotingFailure >> notes [
	^ notes
]
