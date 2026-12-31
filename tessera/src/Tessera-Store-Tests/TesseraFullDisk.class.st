"I am a disk that is full after some appends more: then I take none, and everything else as before."
Class {
	#name : #TesseraFullDisk,
	#superclass : #TesseraPassingDisk,
	#instVars : [ 'left' ],
	#category : 'Tessera-Store-Tests'
}

{ #category : #faults }
TesseraFullDisk >> takesAfter: aCount [
	"aCount appends more."
	left := aCount
]

{ #category : #files }
TesseraFullDisk >> append: aPath bytes: someBytes sync: aBoolean [
	left isNil ifFalse: [
		left = 0 ifTrue: [ ^ Error signal: 'no space left' ].
		left := left - 1 ].
	^ super append: aPath bytes: someBytes sync: aBoolean
]
