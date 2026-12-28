"Fixture of ActorTest and of mt-interp's tests/executor.rs: an actor whose init turn declares the Array that
it is given as its environment (§13.3). It answers how that went, and what a later turn finds bound."
Class {
	#name : #ActorTestEnvironment,
	#superclass : #IdentityObject,
	#instVars : [ 'declared' ],
	#category : 'Kernel-Tests'
}

{ #category : #turns }
ActorTestEnvironment class >> newActorBehaviour: pairs [
	"A test in Rust holds the turn at the allocation, before the declaration."
	Array new: 47.
	^ self basicNew setDeclared:
		([ Actor privateDeclareEnvironment: pairs. #declared ] on: Error do: [ :e | e return: e class name ])
]

{ #category : #turns }
ActorTestEnvironment >> declared [
	^ declared
]

{ #category : #initialization }
ActorTestEnvironment >> setDeclared: aSymbol [
	declared := aSymbol
]

{ #category : #turns }
ActorTestEnvironment >> valueOf: aBinding [
	^ aBinding value
]
