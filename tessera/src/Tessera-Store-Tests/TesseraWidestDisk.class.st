"I keep the most bytes that were ever written with appends and not synced, in all files together: what a sync of anybody's on the same disk may have to wait for."
Class {
	#name : #TesseraWidestDisk,
	#superclass : #TesseraPassingDisk,
	#instVars : [ 'widest', 'unsynced' ],
	#category : 'Tessera-Store-Tests'
}

{ #category : #files }
TesseraWidestDisk >> append: aPath bytes: someBytes sync: aBoolean [
	unsynced := self unsynced + someBytes size.
	widest := self widest max: unsynced.
	aBoolean ifTrue: [ unsynced := 0 ].
	^ super append: aPath bytes: someBytes sync: aBoolean
]

{ #category : #accessing }
TesseraWidestDisk >> unsynced [
	"How much is not synced now."
	^ unsynced ifNil: [ 0 ]
]

{ #category : #accessing }
TesseraWidestDisk >> widest [
	^ widest ifNil: [ 0 ]
]
