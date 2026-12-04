"A fixture of Tessera-Homes-Tests: a shelf of the shop, a remote object with a label and contents, any object of the home — the node of a graph a supplier's closure bundle walks (TesseraShopFixture publishCatalogue:of:; TM5's slice 5b2). Being an identity object of the home, a published shelf crosses as a live reference, where a frozen Array crosses as a tuple."
Class {
	#name : #TesseraShelfFixture,
	#superclass : #TesseraObject,
	#instVars : [ 'label', 'contents' ],
	#category : 'Tessera-Homes-Tests'
}

{ #category : #'instance creation' }
TesseraShelfFixture class >> label: aLabel contents: anObject [
	^ self new setLabel: aLabel contents: anObject
]

{ #category : #accessing }
TesseraShelfFixture >> contents [
	^ contents
]

{ #category : #accessing }
TesseraShelfFixture >> label [
	^ label
]

{ #category : #initialization }
TesseraShelfFixture >> setLabel: aLabel contents: anObject [
	label := aLabel.
	contents := anObject
]
