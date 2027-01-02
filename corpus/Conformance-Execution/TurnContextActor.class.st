"Fixture of ConformanceLiveContextTest (§28.1): an actor that walks the senders of its turn."
Class {
	#name : #TurnContextActor,
	#superclass : #IdentityObject,
	#category : 'Conformance-Execution'
}

{ #category : #turns }
TurnContextActor >> chain [
	"The activations of the turn, from here to its base, each as it prints."
	^ self chainOf: thisContext
]

{ #category : #turns }
TurnContextActor >> chainInABlock [
	^ #(1) asArray inject: nil into: [ :none :one | self chainOf: thisContext ]
]

{ #category : #private }
TurnContextActor >> chainOf: aContext [
	| var context texts |
	context := aContext.
	texts := OrderedCollection new.
	[ context isNil ] whileFalse: [
		texts add: context printString.
		context := context sender ].
	^ texts asArray asReadOnlyCopy
]
