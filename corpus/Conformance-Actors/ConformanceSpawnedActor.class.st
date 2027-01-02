"Fixture of ConformanceActorSpawnTest: a class that answers, as the receiver of an actor's turns, what the arguments of the spec say."
Class {
	#name : #ConformanceSpawnedActor,
	#superclass : #IdentityObject,
	#instVars : [ 'maker', 'count' ],
	#category : 'Conformance-Actors'
}

{ #category : #'actor behaviour' }
ConformanceSpawnedActor class >> newActorBehaviour: aSymbolOrNil [
	aSymbolOrNil isNil ifTrue: [ ^ self made ].
	aSymbolOrNil == #block ifTrue: [ ^ [ 3 ] ].
	aSymbolOrNil == #context ifTrue: [ ^ thisContext ].
	aSymbolOrNil == #exception ifTrue: [ ^ ZeroDivide new ].
	aSymbolOrNil == #value ifTrue: [ ^ 3 ].
	^ Error signal: 'no receiver'
]

{ #category : #'instance creation' }
ConformanceSpawnedActor class >> made [
	"Knows in whose turn it has been made."
	^ self new setMaker: Actor current
]

{ #category : #initialization }
ConformanceSpawnedActor >> setMaker: anActorReferenceOrNil [
	maker := anActorReferenceOrNil.
	count := 0
]

{ #category : #turns }
ConformanceSpawnedActor >> maker [
	^ maker
]

{ #category : #turns }
ConformanceSpawnedActor >> increment [
	^ count := count + 1
]
