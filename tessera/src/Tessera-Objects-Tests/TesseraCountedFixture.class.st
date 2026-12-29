"A fixture of Tessera-Objects-Tests: a place that counts how often it is asked for its hash (TesseraObjectsTest >> testAKeyWithAHashOfItsOwnIsAskedThreeTimesAtMost)."
Class {
	#name : #TesseraCountedFixture,
	#superclass : #TesseraPlaceFixture,
	#instVars : [ 'asked' ],
	#category : 'Tessera-Objects-Tests'
}

{ #category : #accessing }
TesseraCountedFixture >> asked [
	^ asked
]

{ #category : #comparing }
TesseraCountedFixture >> hash [
	asked := (asked ifNil: [ 0 ]) + 1.
	^ super hash
]
