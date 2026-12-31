"I am a disk on which one file cannot be read: the device answers with an error."
Class {
	#name : #TesseraUnreadableDisk,
	#superclass : #TesseraPassingDisk,
	#instVars : [ 'unreadable' ],
	#category : 'Tessera-Store-Tests'
}

{ #category : #'instance creation' }
TesseraUnreadableDisk class >> over: aDisk path: aPath [
	^ (self over: aDisk) path: aPath
]

{ #category : #files }
TesseraUnreadableDisk >> read: aPath from: anOffset count: aCount [
	aPath = unreadable ifTrue: [ ^ Error signal: 'cannot read ' , aPath ].
	^ super read: aPath from: anOffset count: aCount
]

{ #category : #initialization }
TesseraUnreadableDisk >> path: aPath [
	unreadable := aPath
]
