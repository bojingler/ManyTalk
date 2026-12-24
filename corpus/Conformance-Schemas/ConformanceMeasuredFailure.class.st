"Fixture of ConformanceValueSizeTest (§19.8, §19.11.4): a typed failure with a value, a number and
a projected object, usually a ConformanceMeasured, whose description has size limits of its own."
Class {
	#name : #ConformanceMeasuredFailure,
	#superclass : #Error,
	#instVars : [ 'payload', 'code', 'measured' ],
	#escapeSchema : { #tag : #ConformanceMeasuredFailure, #delivery : #typed, #fields : { #messageText : #immutableText, #payload : #completedValue, #code : #scalar, #measured : #projection } },
	#category : 'Conformance-Schemas'
}

{ #category : #'instance creation' }
ConformanceMeasuredFailure class >> payload: aValue [
	^ self new setPayload: aValue code: 7 measured: nil
]

{ #category : #'instance creation' }
ConformanceMeasuredFailure class >> measured: anObject [
	^ self new setPayload: nil code: 7 measured: anObject
]

{ #category : #initialization }
ConformanceMeasuredFailure >> setPayload: aValue code: aNumber measured: anObject [
	payload := aValue.
	code := aNumber.
	measured := anObject
]

{ #category : #accessing }
ConformanceMeasuredFailure >> payload [
	^ payload
]

{ #category : #accessing }
ConformanceMeasuredFailure >> code [
	^ code
]

{ #category : #accessing }
ConformanceMeasuredFailure >> measured [
	^ measured
]
