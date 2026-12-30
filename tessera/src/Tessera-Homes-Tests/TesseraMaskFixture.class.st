"A fixture of Tessera-Homes-Tests: a remote object that says of its class what claim names — #class another class of the home, #classNumber, #classNil and #classFails no class at all — and whose class says of itself that it has another name (TesseraRequestsTest >> testAnObjectIsPublishedAsWhatItIs)."
Class {
	#name : #TesseraMaskFixture,
	#superclass : #TesseraObject,
	#instVars : [ 'claim', 'worn' ],
	#category : 'Tessera-Homes-Tests'
}

{ #category : #'instance creation' }
TesseraMaskFixture class >> claiming: aSymbol [
	^ self new setClaim: aSymbol
]

{ #category : #accessing }
TesseraMaskFixture class >> name [
	^ #TesseraItemFixture
]

{ #category : #accessing }
TesseraMaskFixture >> class [
	claim == #class ifTrue: [ ^ TesseraItemFixture ].
	claim == #classNumber ifTrue: [ ^ 5 ].
	claim == #classNil ifTrue: [ ^ nil ].
	claim == #classFails ifTrue: [ ^ Error signal: 'who asks?' ].
	^ super class
]

{ #category : #initialization }
TesseraMaskFixture >> setClaim: aSymbol [
	claim := aSymbol.
	worn := 0
]

{ #category : #changing }
TesseraMaskFixture >> wear [
	worn := worn + 1.
	^ worn
]
