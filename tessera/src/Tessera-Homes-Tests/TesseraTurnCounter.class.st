"I am the behaviour of an actor that stands in for a home before its warden (TesseraHomeWardenTest): I count the further turns that I am given, and fail in as many of them as I was told to."
Class {
	#name : #TesseraTurnCounter,
	#superclass : #IdentityObject,
	#instVars : [ 'turns', 'failures' ],
	#category : 'Tessera-Homes-Tests'
}

{ #category : #'instance creation' }
TesseraTurnCounter class >> newActorBehaviour: aFailureCount [
	^ self new failing: aFailureCount; yourself
]

{ #category : #operations }
TesseraTurnCounter >> fail [
	^ Error signal: 'a turn that ends in the middle'
]

{ #category : #initialization }
TesseraTurnCounter >> failing: anInteger [
	turns := 0.
	failures := anInteger ifNil: [ 0 ]
]

{ #category : #operations }
TesseraTurnCounter >> goOnAfterALostTurn [
	turns := turns + 1.
	turns <= failures ifTrue: [ self fail ]
]

{ #category : #operations }
TesseraTurnCounter >> nap [
	SystemClock sleepMillis: 50
]

{ #category : #accessing }
TesseraTurnCounter >> turns [
	^ turns
]
