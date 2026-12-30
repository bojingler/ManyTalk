"A fixture of Tessera-Homes-Tests: an application's error that says of itself what claim names — #classNumber, #classNil and #classFails for no class, #textNumber for a message text that is a number, #textOdd for one whose own text is none, #textFails for one that fails — (TesseraRequestsTest >> testAFailureIsRecordedAsWhatItIs)."
Class {
	#name : #TesseraFailureFixture,
	#superclass : #Error,
	#instVars : [ 'claim' ],
	#category : 'Tessera-Homes-Tests'
}

{ #category : #accessing }
TesseraFailureFixture >> claim: aSymbol [
	claim := aSymbol
]

{ #category : #accessing }
TesseraFailureFixture >> class [
	claim == #classNumber ifTrue: [ ^ 5 ].
	claim == #classNil ifTrue: [ ^ nil ].
	claim == #classFails ifTrue: [ ^ Error signal: 'who asks?' ].
	^ super class
]

{ #category : #accessing }
TesseraFailureFixture >> messageText [
	claim == #textNumber ifTrue: [ ^ 5 ].
	claim == #textOdd ifTrue: [ ^ self ].
	claim == #textFails ifTrue: [ ^ Error signal: 'who asks?' ].
	^ super messageText
]

{ #category : #converting }
TesseraFailureFixture >> asString [
	^ #(1 2)
]
