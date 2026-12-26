"A fixture of Tessera-Homes-Tests: a shelf that is equal to every other with equal contents, so that a key that names it hashes by what it holds (TesseraStagingTest)."
Class {
	#name : #TesseraCrateFixture,
	#superclass : #TesseraShelfFixture,
	#category : 'Tessera-Homes-Tests'
}

{ #category : #comparing }
TesseraCrateFixture >> = anObject [
	^ (anObject isKindOf: TesseraCrateFixture) and: [ contents = anObject contents ]
]

{ #category : #comparing }
TesseraCrateFixture >> hash [
	^ contents hash
]
