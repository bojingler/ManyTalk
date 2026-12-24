"Fixture: an identity object with an = and a hash of its own (§1.7.4, F-34.3-347 to F-34.3-357).
My = counts its activations and answers what the test set with answering:: true by default, for
every argument, or the value of a block given the argument. My hash is that of 42, so that a
hashed collection comes to compare me with 42."
Class {
	#name : #ConformanceWrapper,
	#superclass : #IdentityObject,
	#instVars : [ 'answer', 'activations' ],
	#category : 'Conformance-Values'
}

{ #category : #'instance creation' }
ConformanceWrapper class >> answering: anObject [
	"A wrapper whose = answers anObject, or the value of the block anObject given the argument."
	^ self new setAnswer: anObject
]

{ #category : #counting }
ConformanceWrapper class >> differencesFrom: anObject to: anotherObject repeated: anInteger [
	"How many of anInteger sends of ~= between the two answer true: a loop, whose send Level 0 may
	run ahead (ADR-022 C.1)."
	| var count |
	count := 0.
	1 to: anInteger do: [ :i | anObject ~= anotherObject ifTrue: [ count := count + 1 ] ].
	^ count
]

{ #category : #counting }
ConformanceWrapper class >> differencesOfFreshArrays: anInteger [
	"How many of anInteger Arrays made here differ from an equal one and from another: a loop that
	reads its own objects alone, which an attempt of Level 0 runs to its end."
	| var count |
	count := 0.
	1 to: anInteger do: [ :i |
		{ i } ~= { i } ifTrue: [ count := count + 1000 ].
		{ i } ~= { i + 1 } ifTrue: [ count := count + 1 ] ].
	^ count
]

{ #category : #initialization }
ConformanceWrapper >> initialize [
	super initialize.
	answer := true.
	activations := 0
]

{ #category : #initialization }
ConformanceWrapper >> setAnswer: anObject [
	answer := anObject
]

{ #category : #comparing }
ConformanceWrapper >> = anObject [
	activations := activations + 1.
	^ (answer isKindOf: BlockClosure) ifTrue: [ answer value: anObject ] ifFalse: [ answer ]
]

{ #category : #comparing }
ConformanceWrapper >> hash [
	^ 42 hash
]

{ #category : #accessing }
ConformanceWrapper >> activations [
	"How often my = was activated."
	^ activations
]
