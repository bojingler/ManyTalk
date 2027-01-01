"I am the operator's side without a channel: what stands, the homes, and what a home answers to an order, are given to me (TesseraOldVotersTest)."
Class {
	#name : #TesseraToldRestorer,
	#superclass : #TesseraRestorer,
	#instVars : [ 'told', 'homes', 'answer', 'steps', 'disk', 'decisions', 'left', 'older', 'others', 'keys' ],
	#category : 'Tessera-Node-Tests'
}

{ #category : #initialization }
TesseraToldRestorer >> standing: aStructure homes: someConfigurations answering: aBlock [
	"aBlock is given the home and the order, decoded, and answers the result, decoded, or signals."
	told := aStructure.
	homes := someConfigurations.
	answer := aBlock
]

{ #category : #private }
TesseraToldRestorer >> step: aName argument: anArgument [
	aName == #standing ifTrue: [ ^ told ].
	aName == #decisions ifTrue: [ | all from |
		all := decisions ifNil: [ #() ].
		from := anArgument last.
		^ { all copyFrom: from to: (from + 1 min: all size). from + 2 <= all size ifTrue: [ from + 2 ] ifFalse: [ nil ] } ].
	steps := (steps ifNil: [ #() asArray ]) copyWith: { aName. anArgument }.
	^ aName == #surrender ifTrue: [ left ifNil: [ { anArgument first. #(). #(). #(). 0 } ] ] ifFalse: [ nil ]
]

{ #category : #accessing }
TesseraToldRestorer >> steps [
	"What was ordered of the authority, { the step. its argument } each."
	^ steps ifNil: [ #() asArray ]
]

{ #category : #initialization }
TesseraToldRestorer >> disk: aDisk [
	disk := aDisk
]

{ #category : #initialization }
TesseraToldRestorer >> decisions: someRows [
	decisions := someRows
]

{ #category : #private }
TesseraToldRestorer >> disk [
	^ disk
]

{ #category : #private }
TesseraToldRestorer >> homesOf: aNode trust: aTrust [
	^ homes
]

{ #category : #private }
TesseraToldRestorer >> order: someBytes home: aHome of: aGroup within: someMillis [
	^ answer value: aHome value: (TesseraTce decode: someBytes)
]

{ #category : #initialization }
TesseraToldRestorer >> left: aStructure [
	"What the authority answers where a body is given up (TesseraLineages leftBy:)."
	left := aStructure
]

{ #category : #initialization }
TesseraToldRestorer >> older: aCount others: anotherCount [
	"How many backups another one can stand in for, and how many it cannot; the authority takes sixty-four at a time."
	older := aCount.
	others := anotherCount.
	keys := #() asArray
]

{ #category : #accessing }
TesseraToldRestorer >> keys [
	"The key of each turn in which older backups were said to be destroyed."
	^ keys
]

{ #category : #private }
TesseraToldRestorer >> step: aName argument: anArgument key: aKey [
	| now |
	aName == #destroyOlder ifFalse: [ ^ self step: aName argument: anArgument ].
	steps := self steps copyWith: { aName. anArgument }.
	keys := keys copyWith: aKey.
	now := older min: 64.
	older := older - now.
	^ { now. older. others }
]
