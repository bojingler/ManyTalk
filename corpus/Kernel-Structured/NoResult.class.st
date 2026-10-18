"I am signalled by ScopedResult >> value when the fork failed or was cancelled (spec §10.3;
ADR-018 E.7): an observation error carrying the child's outcome, never a new child failure and
never the scope's aggregate again. isFailed and isCancelled say which; failureDescription and
cancellationDescription answer the child's safe descriptions (§19.11). outcome is the child's
Outcome as data."
Class {
	#name : #NoResult,
	#superclass : #Error,
	#instVars : [ 'outcome' ],
	#category : 'Kernel-Structured'
}

{ #category : #'instance creation' }
NoResult class >> on: anOutcome [
	"A NoResult for a child whose outcome is anOutcome, ready to be signalled."
	^ self new setOutcome: anOutcome
]

{ #category : #initialization }
NoResult >> setOutcome: anOutcome [
	outcome := anOutcome.
	messageText := 'the child has no result: ', anOutcome printString
]

{ #category : #accessing }
NoResult >> outcome [
	"The child's Outcome (§9.8)."
	^ outcome
]

{ #category : #testing }
NoResult >> isFailed [
	^ outcome notNil and: [ outcome isFailed ]
]

{ #category : #testing }
NoResult >> isCancelled [
	^ outcome notNil and: [ outcome isCancelled ]
]

{ #category : #accessing }
NoResult >> failureDescription [
	"The child's FailureDescription, or nil when it was cancelled."
	^ outcome ifNotNil: [ :o | o failureDescription ]
]

{ #category : #accessing }
NoResult >> cancellationDescription [
	"The child's CancellationDescription, or nil when it failed."
	^ outcome ifNotNil: [ :o | o cancellationDescription ]
]
