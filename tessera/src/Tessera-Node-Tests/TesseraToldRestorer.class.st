"I am the operator's side without a channel: what stands, the homes, and what a home answers to an order, are given to me (TesseraOldVotersTest)."
Class {
	#name : #TesseraToldRestorer,
	#superclass : #TesseraRestorer,
	#instVars : [ 'told', 'homes', 'answer' ],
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
	^ aName == #standing ifTrue: [ told ] ifFalse: [ self error: aName ]
]

{ #category : #private }
TesseraToldRestorer >> homesOf: aNode trust: aTrust [
	^ homes
]

{ #category : #private }
TesseraToldRestorer >> order: someBytes home: aHome of: aGroup [
	^ answer value: aHome value: (TesseraTce decode: someBytes)
]
