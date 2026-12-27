"Fixture: a wrapper whose own = asks the inherited one, by super, about my target instead of its argument
(§1.7.4, §1.12). activations counts the inherited method."
Class {
	#name : #ConformanceTargetWrapper,
	#superclass : #ConformanceWrapper,
	#instVars : [ 'target' ],
	#category : 'Conformance-Values'
}

{ #category : #'instance creation' }
ConformanceTargetWrapper class >> on: anObject [
	"A wrapper with the target anObject, whose inherited = answers true."
	^ self new setTarget: anObject
]

{ #category : #initialization }
ConformanceTargetWrapper >> setTarget: anObject [
	target := anObject
]

{ #category : #comparing }
ConformanceTargetWrapper >> = anObject [
	^ super = target
]

{ #category : #comparing }
ConformanceTargetWrapper >> hash [
	^ super hash
]
