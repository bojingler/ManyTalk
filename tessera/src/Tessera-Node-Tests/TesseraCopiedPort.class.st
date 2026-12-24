"I am the port to a log that dropped what my replica had not applied, and whose voter's store holds a later copy of its home (TesseraFloorFaultsTest): the first question for entries is answered #compacted, every later one with none."
Class {
	#name : #TesseraCopiedPort,
	#superclass : #TesseraLocalLogPort,
	#instVars : [ 'copy', 'isAsked' ],
	#category : 'Tessera-Node-Tests'
}

{ #category : #initialization }
TesseraCopiedPort >> copy: someBytes [
	copy := someBytes.
	isAsked := false
]

{ #category : #reading }
TesseraCopiedPort >> entriesFrom: anIndex [
	isAsked ifTrue: [ ^ #() ].
	isAsked := true.
	^ #compacted
]

{ #category : #checkpoints }
TesseraCopiedPort >> storedCheckpointOf: aHome [
	^ copy
]

{ #category : #serving }
TesseraCopiedPort >> yieldServing: aBoolean [
	"Nobody waits for my replica's turn."
	^ self
]
