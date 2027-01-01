"Fixture of DeepCopyTest: a key that counts how often it was copied, so that the hash of its copy is another one in
every run."
Class {
	#name : #DeepCopyGenerationFixture,
	#superclass : #IdentityObject,
	#instVars : [ 'generation' ],
	#category : 'Kernel-Tests'
}

{ #category : #accessing }
DeepCopyGenerationFixture >> generation [
	^ generation ifNil: [ 1 ]
]

{ #category : #accessing }
DeepCopyGenerationFixture >> generation: anInteger [
	generation := anInteger
]

{ #category : #copying }
DeepCopyGenerationFixture >> deepCopyInto: copies [
	^ (super deepCopyInto: copies) generation: self generation + 1; yourself
]
