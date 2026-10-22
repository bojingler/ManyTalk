"Fixture (F-34.3-004, F-34.3-060 to F-34.3-062, F-34.3-065, F-34.3-066, F-34.3-222, C-6-006;
spec §16.7.9, §19.4, §19.11.4, §20.4–20.6, Companion §2.5): the failure a member or a parent
signals, with a value payload (#completedValue) — what a failed child derived from its reads,
which the aggregate's description keeps (§16.7.9: 'the descriptive payload may survive through
trusted failure export') — and a #survivingReference, an identity object whose passage each
receiving boundary validates (§19.4): a reference the boundary refuses makes the delivery
descriptive, the field omitted (§19.11.6)."
Class {
	#name : #ConformanceChildFailure,
	#superclass : #Error,
	#instVars : [ 'payload', 'reference' ],
	#escapeSchema : { #tag : #ConformanceChildFailure, #delivery : #typed, #fields : { #messageText : #immutableText, #payload : #completedValue, #reference : #survivingReference }, #omitting : { #signalContext : nil } },
	#category : 'Conformance-ClosedChildren'
}

{ #category : #'instance creation' }
ConformanceChildFailure class >> payload: aValue [
	"A failure carrying aValue and no reference."
	^ self new setPayload: aValue reference: nil
]

{ #category : #'instance creation' }
ConformanceChildFailure class >> payload: aValue reference: anObject [
	"A failure carrying aValue and the surviving reference anObject."
	^ self new setPayload: aValue reference: anObject
]

{ #category : #initialization }
ConformanceChildFailure >> setPayload: aValue reference: anObject [
	payload := aValue.
	reference := anObject
]

{ #category : #accessing }
ConformanceChildFailure >> payload [
	^ payload
]

{ #category : #accessing }
ConformanceChildFailure >> reference [
	^ reference
]
