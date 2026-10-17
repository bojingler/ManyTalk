"Fixture: a value whose single field refers to another value (or nil), used to build the
unfinished-component and direct-cycle construction failures of F-34.3-053. The factories
deliberately expose the two-step construction: allocate, link, complete."
Class {
	#name : #ConformanceLink,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #next ],
	#constraints : { #next : #value },
	#category : 'Conformance-Values'
}

{ #category : #'instance creation' }
ConformanceLink class >> to: aLinkOrNil [
	^ self basicNew setNext: aLinkOrNil; complete
]

{ #category : #'instance creation' }
ConformanceLink class >> unfinishedTo: aLinkOrNil [
	"Construction storage linked to aLinkOrNil but not completed."
	^ self basicNew setNext: aLinkOrNil
]

{ #category : #'instance creation' }
ConformanceLink class >> selfReferential [
	"Construction storage whose field refers to itself; completing it must fail."
	| storage |
	storage := self basicNew.
	storage setNext: storage.
	^ storage
]

{ #category : #initialization }
ConformanceLink >> setNext: aLinkOrNil [
	next := aLinkOrNil
]

{ #category : #accessing }
ConformanceLink >> next [
	^ next
]
