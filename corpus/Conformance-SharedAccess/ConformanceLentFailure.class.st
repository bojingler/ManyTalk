"Fixture of ConformanceWaitingSelectionTest: an exception about an object, which its description describes."
Class {
	#name : #ConformanceLentFailure,
	#superclass : #Error,
	#instVars : [ 'about' ],
	#escapeSchema : { #tag : #ConformanceLentFailure, #delivery : #typed, #fields : { #messageText : #immutableText, #about : #projection } },
	#category : 'Conformance-SharedAccess'
}

{ #category : #'instance creation' }
ConformanceLentFailure class >> about: anObject [
	^ self new setAbout: anObject
]

{ #category : #initialization }
ConformanceLentFailure >> setAbout: anObject [
	about := anObject
]

{ #category : #accessing }
ConformanceLentFailure >> about [
	^ about
]
