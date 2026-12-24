"Fixture of the restart offers' tests: whether I am resumable is computed, and a checkpoint named
#askedIsResumable shows that somebody asked. The runtime does not ask while it makes an offer, so
#resume is not on offer, although my schema names a kind (§19.12.3; ADR-041, question 3)."
Class {
	#name : #ConformanceComputedCondition,
	#superclass : #Error,
	#escapeSchema : { #tag : #ComputedCondition, #delivery : #typed, #resumption : #scalar, #fields : { #messageText : #immutableText } },
	#category : 'Conformance-Schemas'
}

{ #category : #testing }
ConformanceComputedCondition >> isResumable [
	Checkpoint reach: #askedIsResumable.
	^ true
]
