"I hand every call on to a disk; my subclasses do something with some of them first."
Class {
	#name : #TesseraPassingDisk,
	#superclass : #IdentityObject,
	#instVars : [ 'disk' ],
	#category : 'Tessera-Store-Tests'
}

{ #category : #'instance creation' }
TesseraPassingDisk class >> over: aDisk [
	^ self new setDisk: aDisk
]

{ #category : #files }
TesseraPassingDisk >> append: aPath bytes: someBytes sync: aBoolean [
	^ disk append: aPath bytes: someBytes sync: aBoolean
]

{ #category : #files }
TesseraPassingDisk >> delete: aPath [
	^ disk delete: aPath
]

{ #category : #files }
TesseraPassingDisk >> list: aPath [
	^ disk list: aPath
]

{ #category : #files }
TesseraPassingDisk >> read: aPath from: anOffset count: aCount [
	^ disk read: aPath from: anOffset count: aCount
]

{ #category : #files }
TesseraPassingDisk >> replace: aPath bytes: someBytes [
	^ disk replace: aPath bytes: someBytes
]

{ #category : #files }
TesseraPassingDisk >> sizeOf: aPath [
	^ disk sizeOf: aPath
]

{ #category : #files }
TesseraPassingDisk >> truncate: aPath to: aSize [
	^ disk truncate: aPath to: aSize
]

{ #category : #initialization }
TesseraPassingDisk >> setDisk: aDisk [
	disk := aDisk
]
