"Fixture of ConformanceActorSpawnTest: says of itself that it is a safe callable, and a block, and is neither."
Class {
	#name : #ConformanceNoInitializer,
	#superclass : #IdentityObject,
	#category : 'Conformance-Actors'
}

{ #category : #testing }
ConformanceNoInitializer >> isKindOf: aClass [
	^ true
]

{ #category : #testing }
ConformanceNoInitializer >> isBlock [
	^ true
]

{ #category : #accessing }
ConformanceNoInitializer >> numArgs [
	^ 0
]
