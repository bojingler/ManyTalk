"A fixture of Tessera-Objects-Tests: a persistent object that is equal to every other with the same number, as many lines and the same sum of its supplier's prices, so that its hash reads a Set and a Dictionary behind an object without an equality of its own. It may know another one, which plays no part."
Class {
	#name : #TesseraBasketFixture,
	#superclass : #TesseraObject,
	#instVars : [ 'number', 'lines', 'supplier', 'other' ],
	#category : 'Tessera-Objects-Tests'
}

{ #category : #'instance creation' }
TesseraBasketFixture class >> number: anInteger lines: aSet supplier: aSupplierOrNil [
	^ self new setNumber: anInteger lines: aSet supplier: aSupplierOrNil; yourself
]

{ #category : #comparing }
TesseraBasketFixture >> = anObject [
	^ (anObject isKindOf: TesseraBasketFixture) and: [ self signature = anObject signature ]
]

{ #category : #comparing }
TesseraBasketFixture >> hash [
	^ self signature hash
]

{ #category : #accessing }
TesseraBasketFixture >> other: aBasket [
	other := aBasket
]

{ #category : #initialization }
TesseraBasketFixture >> setNumber: anInteger lines: aSet supplier: aSupplierOrNil [
	number := anInteger.
	lines := aSet.
	supplier := aSupplierOrNil
]

{ #category : #comparing }
TesseraBasketFixture >> signature [
	^ { number. lines size. supplier isNil ifTrue: [ 0 ] ifFalse: [ supplier name inject: 0 into: [ :sum :each | sum + each ] ] }
]
