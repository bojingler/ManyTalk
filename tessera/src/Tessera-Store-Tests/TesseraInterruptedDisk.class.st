"I hand every call on to a disk, and before one of them, the n-th, I run a block once (before:do:): what another process of the machine does to the files while somebody reads them."
Class {
	#name : #TesseraInterruptedDisk,
	#superclass : #IdentityObject,
	#instVars : [ 'disk', 'left', 'block' ],
	#category : 'Tessera-Store-Tests'
}

{ #category : #'instance creation' }
TesseraInterruptedDisk class >> over: aDisk before: aNumber do: aBlock [
	^ self new setDisk: aDisk before: aNumber do: aBlock
]

{ #category : #testing }
TesseraInterruptedDisk >> isDone [
	"Whether the block ran."
	^ left = 0
]

{ #category : #private }
TesseraInterruptedDisk >> count [
	left = 0 ifTrue: [ ^ self ].
	left := left - 1.
	left = 0 ifTrue: [ block value ]
]

{ #category : #files }
TesseraInterruptedDisk >> read: aPath from: anOffset count: aCount [
	self count.
	^ disk read: aPath from: anOffset count: aCount
]

{ #category : #files }
TesseraInterruptedDisk >> sizeOf: aPath [
	self count.
	^ disk sizeOf: aPath
]

{ #category : #files }
TesseraInterruptedDisk >> list: aPath [
	self count.
	^ disk list: aPath
]

{ #category : #initialization }
TesseraInterruptedDisk >> setDisk: aDisk before: aNumber do: aBlock [
	disk := aDisk.
	left := aNumber.
	block := aBlock
]
