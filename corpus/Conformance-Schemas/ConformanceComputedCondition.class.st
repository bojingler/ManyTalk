"Fixture of the restart offers' tests: whether I am resumable is computed, and a checkpoint named
#askedIsResumable shows that somebody asked. My signal does, once, as it begins (§5.5.5); an offer goes by
that answer and does not ask (§19.12.3), and lists #resume with the kind that my schema names. Signalled
with the text 'final' I cannot be resumed."
Class {
	#name : #ConformanceComputedCondition,
	#superclass : #Error,
	#escapeSchema : { #tag : #ComputedCondition, #delivery : #typed, #resumption : #scalar, #fields : { #messageText : #immutableText } },
	#category : 'Conformance-Schemas'
}

{ #category : #testing }
ConformanceComputedCondition >> isResumable [
	Checkpoint reach: #askedIsResumable.
	^ (self messageText = 'final') not
]
