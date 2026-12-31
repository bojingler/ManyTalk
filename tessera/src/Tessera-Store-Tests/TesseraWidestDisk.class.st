"I keep how many bytes the widest append had."
Class {
	#name : #TesseraWidestDisk,
	#superclass : #TesseraPassingDisk,
	#instVars : [ 'widest' ],
	#category : 'Tessera-Store-Tests'
}

{ #category : #files }
TesseraWidestDisk >> append: aPath bytes: someBytes sync: aBoolean [
	widest := self widest max: someBytes size.
	^ super append: aPath bytes: someBytes sync: aBoolean
]

{ #category : #accessing }
TesseraWidestDisk >> widest [
	^ widest ifNil: [ 0 ]
]
