"Fixture: a wrapper that overrides =, answering its tag, and sends each protected or guarded
selector to super (§1.7.4, F-34.3-348, F-34.3-354, F-34.3-355). ownActivations counts the
override, activations the inherited method."
Class {
	#name : #ConformanceTaggedWrapper,
	#superclass : #ConformanceWrapper,
	#instVars : [ 'tag', 'ownActivations' ],
	#category : 'Conformance-Values'
}

{ #category : #'instance creation' }
ConformanceTaggedWrapper class >> tag: aBoolean answering: anObject [
	"A wrapper whose own = answers aBoolean and whose inherited = answers anObject."
	^ (self answering: anObject) setTag: aBoolean
]

{ #category : #initialization }
ConformanceTaggedWrapper >> initialize [
	super initialize.
	tag := true.
	ownActivations := 0
]

{ #category : #initialization }
ConformanceTaggedWrapper >> setTag: aBoolean [
	tag := aBoolean
]

{ #category : #comparing }
ConformanceTaggedWrapper >> = anObject [
	ownActivations := ownActivations + 1.
	^ tag
]

{ #category : #comparing }
ConformanceTaggedWrapper >> hash [
	^ super hash
]

{ #category : #accessing }
ConformanceTaggedWrapper >> ownActivations [
	^ ownActivations
]

{ #category : #'super sends' }
ConformanceTaggedWrapper >> superEquals: anObject [
	^ super = anObject
]

{ #category : #'super sends' }
ConformanceTaggedWrapper >> superDiffers: anObject [
	"The negation of my own =, not of the inherited one (§1.7.4)."
	^ super ~= anObject
]

{ #category : #'super sends' }
ConformanceTaggedWrapper >> differsAbove: anObject [
	"The negation of the inherited =."
	^ (super = anObject) not
]

{ #category : #'super sends' }
ConformanceTaggedWrapper >> superIdentical: anObject [
	^ super == anObject
]

{ #category : #'super sends' }
ConformanceTaggedWrapper >> superNotIdentical: anObject [
	^ super ~~ anObject
]

{ #category : #'super sends' }
ConformanceTaggedWrapper >> superIdentityHash [
	^ super identityHash
]
