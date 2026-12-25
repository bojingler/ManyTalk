"Fixture of ConformanceCoreValuesTest (F-34.3-377, F-34.3-379): a typed failure with one payload field,
which holds any value or a reference that may cross."
Class {
	#name : #ConformanceCoreFailure,
	#superclass : #Error,
	#instVars : [ 'payload' ],
	#escapeSchema : { #tag : #ConformanceCoreFailure, #delivery : #typed, #fields : { #messageText : #immutableText, #payload : #optional } },
	#category : 'Conformance-Values'
}

{ #category : #'instance creation' }
ConformanceCoreFailure class >> payload: anObject [
	^ self new setPayload: anObject
]

{ #category : #initialization }
ConformanceCoreFailure >> setPayload: anObject [
	payload := anObject
]

{ #category : #accessing }
ConformanceCoreFailure >> payload [
	^ payload
]
