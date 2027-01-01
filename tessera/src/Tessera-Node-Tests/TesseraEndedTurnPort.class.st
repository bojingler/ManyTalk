"The port of TesseraEndedTurnAddress."
Class {
	#name : #TesseraEndedTurnPort,
	#superclass : #TesseraNodeLogPort,
	#instVars : [ 'at', 'proposed' ],
	#category : 'Tessera-Node-Tests'
}

{ #category : #test }
TesseraEndedTurnPort >> at: aNumber [
	at := aNumber
]

{ #category : #proposing }
TesseraEndedTurnPort >> propose: aType home: aHome payload: someBytes term: aTermOrNil whileWaiting: aBlock [
	proposed := aType.
	^ super propose: aType home: aHome payload: someBytes term: aTermOrNil whileWaiting: aBlock
]

{ #category : #faults }
TesseraEndedTurnPort >> crashPoint: aName [
	(aName = #beforeApply and: [ proposed = #mutationCompletion ]) ifFalse: [ ^ nil ].
	at := at - 1.
	^ at = 0 ifTrue: [ ByteArray new: 1099511627776 ] ifFalse: [ nil ]
]
