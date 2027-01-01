"I am the port of TesseraStaleTermAddress: once my replica leads I say so for ever, in the term that it began."
Class {
	#name : #TesseraStaleTermPort,
	#superclass : #TesseraLocalLogPort,
	#category : 'Tessera-Homes-Tests'
}

{ #category : #terms }
TesseraStaleTermPort >> leaderTermFor: aTermOrNil [
	^ aTermOrNil ifNil: [ super leaderTermFor: nil ]
]
