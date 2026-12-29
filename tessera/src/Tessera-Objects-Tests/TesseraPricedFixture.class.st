"A fixture of Tessera-Objects-Tests: an object whose hash is a price that it looks up in a Dictionary under a key with a hash of its class's own (TesseraObjectsTest >> testAKeyThatLooksSomethingUpIsFoundInEachOfTwoDictionaries)."
Class {
	#name : #TesseraPricedFixture,
	#superclass : #TesseraObject,
	#instVars : [ 'prices', 'key' ],
	#category : 'Tessera-Objects-Tests'
}

{ #category : #initialization }
TesseraPricedFixture >> setPrices: aDictionary key: anObject [
	prices := aDictionary.
	key := anObject
]

{ #category : #comparing }
TesseraPricedFixture >> price [
	^ prices at: key ifAbsent: [ 0 ]
]

{ #category : #comparing }
TesseraPricedFixture >> = anObject [
	^ (anObject isKindOf: TesseraPricedFixture) and: [ self price = anObject price ]
]

{ #category : #comparing }
TesseraPricedFixture >> hash [
	^ self price hash
]
