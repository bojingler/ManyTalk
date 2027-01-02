"I am signalled by a TesseraHashedFill to leave the transaction in which it asked a key for its hash: my escape schema carries the number out, and everything that was written in there is undone (TesseraHashedFill hashAskedOf:)."
Class {
	#name : #TesseraHashesTaken,
	#superclass : #Error,
	#instVars : [ 'number' ],
	#escapeSchema : { #tag : #TesseraHashesTaken, #delivery : #typed, #fields : { #messageText : #immutableText, #number : #scalar }, #omitting : { #signalContext : nil } },
	#category : 'Tessera-Objects'
}

{ #category : #accessing }
TesseraHashesTaken >> number [
	^ number
]

{ #category : #initialization }
TesseraHashesTaken >> setNumber: anInteger [
	number := anInteger
]
