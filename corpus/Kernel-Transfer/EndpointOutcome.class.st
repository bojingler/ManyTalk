"I am what TransferReceiver >> awaitOutcomeOrOffer answers when the producer offers nothing (spec
§19.12.12; ADR-041 K): the endpoint's state as data, #ready, #claimed, #abandoned, #failed or
#cancelled. A failed or cancelled one carries the producer's safe description, whose lapsedOffer says
what it had offered. I never hold the result, its root or its unit: at #ready these are in escrow until
the recipient claims them, and asking claims nothing.

	step := receiver awaitOutcomeOrOffer.
	(step isKindOf: LiveOffer)
		ifTrue: [ step answer: #useAlternative ]
		ifFalse: [ step isReady ifTrue: [ widget := receiver claim ] ]

I am a value and pass every boundary."
Class {
	#name : #EndpointOutcome,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #state, #description ],
	#category : 'Kernel-Transfer'
}

{ #category : #'instance creation' }
EndpointOutcome class >> state: aSymbol description: aDescriptionOrNil [
	"The outcome of an endpoint in the state aSymbol; TransferReceiver >> awaitOutcomeOrOffer makes me."
	^ self basicNew setState: aSymbol description: aDescriptionOrNil; complete
]

{ #category : #private }
EndpointOutcome >> setState: aSymbol description: aDescriptionOrNil [
	state := aSymbol.
	description := aDescriptionOrNil
]

{ #category : #accessing }
EndpointOutcome >> state [
	"#ready, #claimed, #abandoned, #failed or #cancelled."
	^ state
]

{ #category : #testing }
EndpointOutcome >> isReady [
	"Whether the result is in escrow, to be claimed."
	^ state == #ready
]

{ #category : #testing }
EndpointOutcome >> isClaimed [
	^ state == #claimed
]

{ #category : #testing }
EndpointOutcome >> isAbandoned [
	^ state == #abandoned
]

{ #category : #testing }
EndpointOutcome >> isFailed [
	^ state == #failed
]

{ #category : #testing }
EndpointOutcome >> isCancelled [
	^ state == #cancelled
]

{ #category : #accessing }
EndpointOutcome >> failureDescription [
	"The FailureDescription of a failed producer; nil otherwise."
	^ self isFailed ifTrue: [ description ] ifFalse: [ nil ]
]

{ #category : #accessing }
EndpointOutcome >> cancellationDescription [
	"The CancellationDescription of a cancelled producer; nil otherwise."
	^ self isCancelled ifTrue: [ description ] ifFalse: [ nil ]
]

{ #category : #printing }
EndpointOutcome >> printOn: aStream [
	aStream nextPutAll: 'an EndpointOutcome('; print: state; nextPut: $)
]
