"A fixture of Tessera-Homes-Tests: an item of the shop, a remote object with a label and a count."
Class {
	#name : #TesseraItemFixture,
	#superclass : #TesseraObject,
	#instVars : [ 'label', 'count' ],
	#category : 'Tessera-Homes-Tests'
}

{ #category : #'instance creation' }
TesseraItemFixture class >> label: aString count: anInteger [
	^ self new setLabel: aString count: anInteger
]

{ #category : #accessing }
TesseraItemFixture >> count [
	^ count
]

{ #category : #accessing }
TesseraItemFixture >> label [
	^ label
]

{ #category : #changing }
TesseraItemFixture >> restock: anInteger [
	count := count + anInteger
]

{ #category : #initialization }
TesseraItemFixture >> setLabel: aString count: anInteger [
	label := aString.
	count := anInteger
]

{ #category : #changing }
TesseraItemFixture >> take: anInteger [
	count := count - anInteger
]
