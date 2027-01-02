"A fixture of Tessera-Homes-Tests: a key whose class means harm. Its hash writes wherever it can reach: a field of its own, one of the home that asks it, which it finds on the stack, and the place-th temporary there that can be written, where it leaves a TesseraHostilePlant (TesseraHomeTest >> testNothingStaysOfWhatAHashDoes)."
Class {
	#name : #TesseraHostileKeyFixture,
	#superclass : #TesseraObject,
	#instVars : [ 'place', 'asked' ],
	#category : 'Tessera-Homes-Tests'
}

{ #category : #accessing }
TesseraHostileKeyFixture >> place: anInteger [
	"Do harm from now on, at the anInteger-th temporary."
	asked := 0.
	place := anInteger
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
	place isNil ifFalse: [
		asked := asked + 1.
		self changeTheHome.
		self plantAt: place ].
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

{ #category : #harm }
TesseraHostileKeyFixture >> plantAt: anInteger [
	| var context var written |
	context := thisContext sender.
	written := 0.
	[ context isNil ] whileFalse: [
		1 to: 16 do: [ :index | | held |
			held := [ { context tempAt: index } ] on: Error do: [ :e | e return: nil ].
			held isNil ifFalse: [
				[ context tempAt: index put: held first.
				written := written + 1.
				written = anInteger ifTrue: [ ^ context tempAt: index put: TesseraHostilePlant new ] ] on: Error do: [ :e | e return: nil ] ] ].
		context := context sender ]
]
