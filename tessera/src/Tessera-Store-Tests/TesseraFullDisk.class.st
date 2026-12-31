"I hand every call on to a disk until I am full: then I take no append any more, and everything else as before."
Class {
	#name : #TesseraFullDisk,
	#superclass : #IdentityObject,
	#instVars : [ 'disk', 'left' ],
	#category : 'Tessera-Store-Tests'
}

{ #category : #'instance creation' }
TesseraFullDisk class >> over: aDisk [
	^ self new setDisk: aDisk
]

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
	^ disk append: aPath bytes: someBytes sync: aBoolean
]

{ #category : #files }
TesseraFullDisk >> delete: aPath [
	^ disk delete: aPath
]

{ #category : #files }
TesseraFullDisk >> list: aPath [
	^ disk list: aPath
]

{ #category : #files }
TesseraFullDisk >> read: aPath from: anOffset count: aCount [
	^ disk read: aPath from: anOffset count: aCount
]

{ #category : #files }
TesseraFullDisk >> sizeOf: aPath [
	^ disk sizeOf: aPath
]

{ #category : #initialization }
TesseraFullDisk >> setDisk: aDisk [
	disk := aDisk
]
