"I hold answers that are decided before anything has failed (spec §19.12.6; ADR-041 F): for the
exceptions that an entry selects, the restart to choose and its arguments. An operation that is given
me applies the first entry that fits, at the signal point and without running any code of mine.

Only the runtime makes me, and I am read-only. No operation of this version makes or takes one yet."
Class {
	#name : #AnswerPlan,
	#superclass : #IdentityObject,
	#instVars : [ 'rows' ],
	#category : 'Kernel-Exceptions'
}

{ #category : #'instance creation' }
AnswerPlan class >> new [
	"A plan is made of its entries."
	^ self shouldNotImplement
]

{ #category : #converting }
AnswerPlan >> asCapturePlan [
	"The plan that governs a child by me and requests nothing else (ADR-041 G)."
	^ CapturePlan answering: self
]
