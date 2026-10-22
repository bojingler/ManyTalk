"Fixture (F-34.3-103; spec §19.4–19.5, §19.11.6, §4.21.10): the failure a member signals carrying
one of its delegated allocations as its #survivingReference beside a value payload. The member's
abort boundary refuses a reference into the member's own discarded storage, so the aggregate's
description omits that field and keeps the others (§19.5: 'A failed child cannot export a
reference to one of its discarded delegated allocations')."
Class {
	#name : #ConformanceAllocationFailure,
	#superclass : #Error,
	#instVars : [ 'payload', 'reference' ],
	#escapeSchema : { #tag : #ConformanceAllocationFailure, #delivery : #typed, #fields : { #messageText : #immutableText, #payload : #completedValue, #reference : #survivingReference }, #omitting : { #signalContext : nil } },
	#category : 'Conformance-Allocation'
}

{ #category : #'instance creation' }
ConformanceAllocationFailure class >> payload: aValue reference: anObject [
	^ self new setPayload: aValue reference: anObject
]

{ #category : #initialization }
ConformanceAllocationFailure >> setPayload: aValue reference: anObject [
	payload := aValue.
	reference := anObject
]

{ #category : #accessing }
ConformanceAllocationFailure >> payload [
	^ payload
]

{ #category : #accessing }
ConformanceAllocationFailure >> reference [
	^ reference
]
