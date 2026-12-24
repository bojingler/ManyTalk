"I am signalled when an independent child's failure is delivered as control without a typed
reconstruction (spec §9.5, §19.11.8; ADR-011 F.3): Future >> value, join and TransferReceiver >>
claim on a failed producer whose description is descriptive or minimal signal me, carrying the
FailureDescription — never an instance of the original exception class (F-34.3-182). Handlers
read the description (description, failureDescription), its tag and whether it is descriptive;
the producer's exception graph is not exported. I am an Error with my own escape schema: the
description is a read-only object admissible for repeated observation, so it survives a further
boundary as a surviving reference. IndependentFailure on: aDescription builds me; signalling is
the ordinary signal."
Class {
	#name : #IndependentFailure,
	#superclass : #Error,
	#instVars : [ 'failureDescription' ],
	#escapeSchema : { #tag : #IndependentFailure, #delivery : #typed, #fields : { #messageText : #immutableText, #failureDescription : #survivingReference }, #causalLimit : 16 },
	#category : 'Kernel-Concurrency'
}

{ #category : #'instance creation' }
IndependentFailure class >> on: aFailureDescription [
	"A failure carrying aFailureDescription, ready to be signalled."
	^ self new setDescription: aFailureDescription
]

{ #category : #initialization }
IndependentFailure >> setDescription: aFailureDescription [
	failureDescription := aFailureDescription.
	messageText := 'independent failure: ', aFailureDescription printString
]

{ #category : #accessing }
IndependentFailure >> failureDescription [
	^ failureDescription
]

{ #category : #accessing }
IndependentFailure >> description [
	"The safe description of the producer's failure (ADR-011 F.3)."
	^ failureDescription
]

{ #category : #accessing }
IndependentFailure >> tag [
	"The tag name of the producer's failure."
	^ failureDescription tag
]

{ #category : #accessing }
IndependentFailure >> lapsedOffer [
	"What the producer offered when it failed (§19.12.11), as my description has it, or nil."
	^ failureDescription lapsedOffer
]

{ #category : #testing }
IndependentFailure >> isDescriptive [
	"Whether the producer's failure was delivered descriptively (no typed reconstruction)."
	^ failureDescription isDescriptive
]
