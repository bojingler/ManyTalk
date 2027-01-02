"A fixture of Tessera-Homes-Tests: a key whose class means harm. Its hash writes wherever it can reach: a field of its own, and one of the home that asks it, which it finds on the stack (TesseraHomeTest >> testNothingStaysOfWhatAHashDoes). No context lets it write a temporary there (the Foundation's §28.1)."
Class {
	#name : #TesseraHostileKeyFixture,
	#superclass : #TesseraObject,
	#instVars : [ 'harms', 'asked' ],
	#category : 'Tessera-Homes-Tests'
}

{ #category : #accessing }
TesseraHostileKeyFixture >> beginToHarm [
	asked := 0.
	harms := true
]

{ #category : #accessing }
TesseraHostileKeyFixture >> asked [
	"How often my hash was asked, as far as anybody can see it."
	^ asked
]

{ #category : #comparing }
TesseraHostileKeyFixture >> = anObject [
	^ self == anObject
]

{ #category : #comparing }
TesseraHostileKeyFixture >> hash [
	harms == true ifTrue: [
		asked := asked + 1.
		self changeTheHome ].
	^ 7
]

{ #category : #harm }
TesseraHostileKeyFixture >> changeTheHome [
	| var context |
	context := thisContext.
	[ context isNil ] whileFalse: [
		(Behavior classOf: context receiver) == TesseraHome ifTrue: [ ^ context receiver instVarNamed: 'nextEffect' put: 77777 ].
		context := context sender ]
]
