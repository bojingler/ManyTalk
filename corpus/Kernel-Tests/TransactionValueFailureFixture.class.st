"Fixture of TransactionFailureTest (ADR-019 L.3): a typed failure carrying a #completedValue
payload, so that a value the aborted attempt built is copied out of its chunks — or, beyond the
copy's bound, makes the delivery descriptive."
Class {
	#name : #TransactionValueFailureFixture,
	#superclass : #Error,
	#instVars : [ 'payload' ],
	#escapeSchema : { #tag : #TransactionValueFailureFixture, #delivery : #typed, #fields : { #messageText : #immutableText, #payload : #completedValue }, #omitting : { #signalContext : nil } },
	#category : 'Kernel-Tests'
}

{ #category : #initialization }
TransactionValueFailureFixture >> setPayload: aValue [
	payload := aValue
]

{ #category : #accessing }
TransactionValueFailureFixture >> payload [
	^ payload
]
