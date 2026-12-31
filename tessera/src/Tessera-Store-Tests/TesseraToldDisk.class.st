"I tell somebody the path of each file before it is read."
Class {
	#name : #TesseraToldDisk,
	#superclass : #TesseraPassingDisk,
	#instVars : [ 'teller' ],
	#category : 'Tessera-Store-Tests'
}

{ #category : #'instance creation' }
TesseraToldDisk class >> over: aDisk telling: aBlock [
	^ (self over: aDisk) teller: aBlock
]

{ #category : #files }
TesseraToldDisk >> read: aPath from: anOffset count: aCount [
	teller value: aPath.
	^ super read: aPath from: anOffset count: aCount
]

{ #category : #initialization }
TesseraToldDisk >> teller: aBlock [
	teller := aBlock
]
