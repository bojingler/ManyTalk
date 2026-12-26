"A fixture of Tessera-Objects-Tests: a persistent object that is equal to every other with the same aisle and shelf, so that a Set or a Dictionary places it by its fields."
Class {
	#name : #TesseraPlaceFixture,
	#superclass : #TesseraObject,
	#instVars : [ 'aisle', 'shelf' ],
	#category : 'Tessera-Objects-Tests'
}

{ #category : #'instance creation' }
TesseraPlaceFixture class >> aisle: anObject shelf: anInteger [
	^ self new setAisle: anObject shelf: anInteger; yourself
]

{ #category : #comparing }
TesseraPlaceFixture >> = anObject [
	^ (anObject isKindOf: TesseraPlaceFixture) and: [ aisle = anObject aisle and: [ shelf = anObject shelf ] ]
]

{ #category : #accessing }
TesseraPlaceFixture >> aisle [
	^ aisle
]

{ #category : #comparing }
TesseraPlaceFixture >> hash [
	"Fails where the shelf is no number."
	^ (aisle hash bitXor: shelf hash) bitAnd: shelf * 0 + 16r3FFFFFFF
]

{ #category : #initialization }
TesseraPlaceFixture >> setAisle: anObject shelf: anInteger [
	aisle := anObject.
	shelf := anInteger
]

{ #category : #accessing }
TesseraPlaceFixture >> shelf [
	^ shelf
]
