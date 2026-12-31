"I hand every call on to a disk and keep how many bytes the widest append had."
Class {
	#name : #TesseraWidestDisk,
	#superclass : #IdentityObject,
	#instVars : [ 'disk', 'widest' ],
	#category : 'Tessera-Store-Tests'
}

{ #category : #'instance creation' }
TesseraWidestDisk class >> over: aDisk [
	^ self new setDisk: aDisk
]

{ #category : #files }
TesseraWidestDisk >> append: aPath bytes: someBytes sync: aBoolean [
	widest := widest max: someBytes size.
	^ disk append: aPath bytes: someBytes sync: aBoolean
]

{ #category : #files }
TesseraWidestDisk >> delete: aPath [
	^ disk delete: aPath
]

{ #category : #accessing }
TesseraWidestDisk >> widest [
	^ widest
]

{ #category : #initialization }
TesseraWidestDisk >> setDisk: aDisk [
	disk := aDisk.
	widest := 0
]
