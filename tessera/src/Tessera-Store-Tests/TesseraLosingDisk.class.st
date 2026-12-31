"I am a disk that loses the third append to a file whose path holds some words: zeros stand in the place of its bytes."
Class {
	#name : #TesseraLosingDisk,
	#superclass : #TesseraPassingDisk,
	#instVars : [ 'words', 'count' ],
	#category : 'Tessera-Store-Tests'
}

{ #category : #'instance creation' }
TesseraLosingDisk class >> over: aDisk path: aString [
	^ (self over: aDisk) words: aString
]

{ #category : #files }
TesseraLosingDisk >> append: aPath bytes: someBytes sync: aBoolean [
	(aPath includesSubstring: words) ifTrue: [
		count := count + 1.
		count = 3 ifTrue: [ ^ super append: aPath bytes: (someBytes copyFrom: 1 to: 12) , (ByteArray new: someBytes size - 12) sync: aBoolean ] ].
	^ super append: aPath bytes: someBytes sync: aBoolean
]

{ #category : #initialization }
TesseraLosingDisk >> words: aString [
	words := aString.
	count := 0
]
