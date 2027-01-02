"A fixture of Tessera-Homes-Tests: a key whose hash its class defines, and which does as it was told meanwhile: nothing, ask for so many bytes, go round so many times (an Array of the number), without end, or signal an error (TesseraHomeTest >> testTheHashOfACopiedKeyIsWithinBounds)."
Class {
	#name : #TesseraCostlyKeyFixture,
	#superclass : #TesseraObject,
	#instVars : [ 'task' ],
	#category : 'Tessera-Homes-Tests'
}

{ #category : #accessing }
TesseraCostlyKeyFixture >> task: anIntegerOrSymbol [
	task := anIntegerOrSymbol
]

{ #category : #comparing }
TesseraCostlyKeyFixture >> = anObject [
	^ self == anObject
]

{ #category : #comparing }
TesseraCostlyKeyFixture >> hash [
	task == #spin ifTrue: [ [ true ] whileTrue: [ ] ].
	task == #fail ifTrue: [ TesseraFailureFixture new signal: 'no hash today' ].
	task isInteger ifTrue: [ ByteArray new: task ].
	task isArray ifTrue: [ task first timesRepeat: [ ] ].
	^ self identityHash
]
