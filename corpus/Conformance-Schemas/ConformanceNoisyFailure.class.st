"Fixture (F-34.3-175): an exception whose accessor, messageText, printer, equality and hash
methods all count their invocations in a SharedStorage cell created at boot. The trusted encoder
reads my payload by position (§19.11.5): after an export the count is unchanged."
Class {
	#name : #ConformanceNoisyFailure,
	#superclass : #Error,
	#instVars : [ 'payload' ],
	#classVars : [ 'Log' ],
	#escapeSchema : { #tag : #ConformanceNoisyFailure, #delivery : #typed, #fields : { #messageText : #immutableText, #payload : #immutableText } },
	#category : 'Conformance-Schemas'
}

{ #category : #'class initialization' }
ConformanceNoisyFailure class >> initialize [
	"Boot phase: the counter lives in shared storage (ADR-009 P1)."
	Log := SharedStorage size: 1 initial: 0
]

{ #category : #logging }
ConformanceNoisyFailure class >> resetLog [
	Log at: 1 put: 0
]

{ #category : #logging }
ConformanceNoisyFailure class >> touches [
	^ Log at: 1
]

{ #category : #logging }
ConformanceNoisyFailure class >> touch [
	Log at: 1 put: (Log at: 1) + 1
]

{ #category : #initialization }
ConformanceNoisyFailure >> setPayload: aString [
	payload := aString
]

{ #category : #accessing }
ConformanceNoisyFailure >> payload [
	self class touch.
	^ payload
]

{ #category : #accessing }
ConformanceNoisyFailure >> messageText [
	self class touch.
	^ 'noisy'
]

{ #category : #printing }
ConformanceNoisyFailure >> printOn: aStream [
	self class touch.
	aStream nextPutAll: 'noisy'
]

{ #category : #comparing }
ConformanceNoisyFailure >> = anObject [
	self class touch.
	^ self == anObject
]

{ #category : #comparing }
ConformanceNoisyFailure >> hash [
	self class touch.
	^ self identityHash
]
