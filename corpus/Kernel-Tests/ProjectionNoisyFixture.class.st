"Fixture of ExportProjectionTest (ADR-016 §3, as F-34.3-175 for schemas): an identity object with
a projection whose accessor, printer, equality and hash methods count their invocations in a
SharedStorage cell created at boot. The trusted encoder reads the projected fields by position
(§19.11.5), so describing me leaves the count unchanged."
Class {
	#name : #ProjectionNoisyFixture,
	#superclass : #IdentityObject,
	#instVars : [ 'payload' ],
	#classVars : [ 'Log' ],
	#exportProjection : { #fields : { #payload : #projection } },
	#category : 'Kernel-Tests'
}

{ #category : #'class initialization' }
ProjectionNoisyFixture class >> initialize [
	"Boot phase: the counter lives in shared storage (ADR-009 P1)."
	Log := SharedStorage size: 1 initial: 0
]

{ #category : #logging }
ProjectionNoisyFixture class >> resetLog [
	Log at: 1 put: 0
]

{ #category : #logging }
ProjectionNoisyFixture class >> touches [
	^ Log at: 1
]

{ #category : #logging }
ProjectionNoisyFixture class >> touch [
	Log at: 1 put: (Log at: 1) + 1
]

{ #category : #'instance creation' }
ProjectionNoisyFixture class >> payload: anObject [
	^ self new setPayload: anObject
]

{ #category : #initialization }
ProjectionNoisyFixture >> setPayload: anObject [
	payload := anObject
]

{ #category : #accessing }
ProjectionNoisyFixture >> payload [
	self class touch.
	^ payload
]

{ #category : #printing }
ProjectionNoisyFixture >> printOn: aStream [
	self class touch.
	aStream nextPutAll: 'noisy'
]

{ #category : #comparing }
ProjectionNoisyFixture >> = anObject [
	self class touch.
	^ self == anObject
]

{ #category : #comparing }
ProjectionNoisyFixture >> hash [
	self class touch.
	^ self identityHash
]
