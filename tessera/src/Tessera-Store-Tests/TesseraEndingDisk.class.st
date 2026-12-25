"I am a TesseraMemoryDisk whose process ends just before its n-th change (endBefore:), so that a store can be opened over what each point of an operation leaves behind (TesseraStoreEndingTest)."
Class {
	#name : #TesseraEndingDisk,
	#superclass : #TesseraMemoryDisk,
	#instVars : [ 'left' ],
	#category : 'Tessera-Store-Tests'
}

{ #category : #faults }
TesseraEndingDisk >> endBefore: anIntegerOrNil [
	"After anIntegerOrNil further changes the process ends; never for nil."
	left := anIntegerOrNil
]

{ #category : #private }
TesseraEndingDisk >> change: aText [
	left isNil ifTrue: [ ^ self ].
	left = 0 ifTrue: [ ^ Error signal: 'the process ended before ' , aText ].
	left := left - 1
]

{ #category : #files }
TesseraEndingDisk >> append: aPath bytes: someBytes sync: aBoolean [
	self change: 'append ' , aPath.
	^ super append: aPath bytes: someBytes sync: aBoolean
]

{ #category : #files }
TesseraEndingDisk >> delete: aPath [
	self change: 'delete ' , aPath.
	^ super delete: aPath
]

{ #category : #files }
TesseraEndingDisk >> replace: aPath bytes: someBytes [
	self change: 'replace ' , aPath.
	^ super replace: aPath bytes: someBytes
]

{ #category : #files }
TesseraEndingDisk >> truncate: aPath to: aSize [
	self change: 'truncate ' , aPath.
	^ super truncate: aPath to: aSize
]
