"A TesseraMemoryDisk that counts how often a checkpoint is read (review-tm9d)."
Class {
	#name : #TesseraCountingDisk,
	#superclass : #TesseraMemoryDisk,
	#instVars : [ 'reads' ],
	#category : 'Tessera-Store-Tests'
}

{ #category : #files }
TesseraCountingDisk >> read: aPath from: anOffset count: aCount [
	(aPath includesSubstring: 'checkpoints/') ifTrue: [ reads := self checkpointReads + 1 ].
	^ super read: aPath from: anOffset count: aCount
]

{ #category : #files }
TesseraCountingDisk >> checkpointReads [
	^ reads ifNil: [ 0 ]
]
