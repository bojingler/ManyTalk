"I am the terminal outcome of an independent child as data (spec §9.8; ADR-011 C.2, C.5): a
fresh read-only identity object (tag VALUE) that awaitOutcome answers, holding the variant
(#succeeded, #failed or #cancelled) and the payload — the result, the FailureDescription or the
CancellationDescription. Observing me never signals the producer's failure and never delivers
its cancellation (§9.8.2, F-34.3-107): isSucceeded isFailed isCancelled result
failureDescription cancellationDescription are plain reads of my two slots, which the runtime
fills (mt_core::layout::outcome_object) before freezing me. Repeated observations of one future
answer fresh wrappers over the same payload identity (§9.8.4, F-34.3-110). I pass every boundary
(a read-only object). isCompleted, value and cancellation are synonyms of isSucceeded, result and
cancellationDescription for readers who think in Future vocabulary.

The supervisory idiom of §9.8.6:

	outcome := dependency awaitOutcome.
	outcome isCancelled
		ifTrue: [ self useFallback ]
		ifFalse: [ outcome isFailed
			ifTrue: [ self recordFailure: outcome failureDescription ]
			ifFalse: [ self useResult: outcome result ] ]"
Class {
	#name : #Outcome,
	#superclass : #IdentityObject,
	#instVars : [ 'variant', 'payload' ],
	#category : 'Kernel-Concurrency'
}

{ #category : #'instance creation' }
Outcome class >> new [
	"Outcomes are created by Future >> awaitOutcome (the futureAwaitOutcome primitive), never directly."
	^ self shouldNotImplement
]

{ #category : #accessing }
Outcome >> variant [
	"#succeeded, #failed or #cancelled (§9.8.2)."
	^ variant
]

{ #category : #accessing }
Outcome >> payload [
	"The result, the FailureDescription or the CancellationDescription, by variant."
	^ payload
]

{ #category : #testing }
Outcome >> isSucceeded [
	^ variant == #succeeded
]

{ #category : #testing }
Outcome >> isCompleted [
	"Synonym of isSucceeded (the Future vocabulary)."
	^ self isSucceeded
]

{ #category : #testing }
Outcome >> isFailed [
	^ variant == #failed
]

{ #category : #testing }
Outcome >> isCancelled [
	^ variant == #cancelled
]

{ #category : #accessing }
Outcome >> result [
	"The boundary-valid producer result of a succeeded outcome, under its own sharing protocol
	(§9.8.2: no clone, no weakened handle); nil otherwise."
	^ self isSucceeded ifTrue: [ payload ] ifFalse: [ nil ]
]

{ #category : #accessing }
Outcome >> value [
	"Synonym of result."
	^ self result
]

{ #category : #accessing }
Outcome >> failureDescription [
	"The safe FailureDescription of a failed outcome (§9.7, §19.11.10); nil otherwise."
	^ self isFailed ifTrue: [ payload ] ifFalse: [ nil ]
]

{ #category : #accessing }
Outcome >> cancellationDescription [
	"The CancellationDescription of a cancelled outcome; nil otherwise. Reading it is not
	cancellation and signals nothing; value and join signal ProducerCancelled carrying it (§9.3)."
	^ self isCancelled ifTrue: [ payload ] ifFalse: [ nil ]
]

{ #category : #accessing }
Outcome >> cancellation [
	"Synonym of cancellationDescription."
	^ self cancellationDescription
]

{ #category : #printing }
Outcome >> printOn: aStream [
	aStream nextPutAll: 'an Outcome('; print: variant.
	self isSucceeded ifFalse: [ aStream space; print: payload ].
	aStream nextPut: $)
]
