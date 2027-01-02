"A fixture of Tessera-Objects-Tests: a place whose hash takes long, so that how often it is asked shows in the work that it takes: whatever a hash writes is undone (TesseraObjectsTest >> testAKeyWithAHashOfItsOwnIsAskedTwiceAtMost). And a class with one variable more than its superclass (TesseraStoredClassesTest)."
Class {
	#name : #TesseraCountedFixture,
	#superclass : #TesseraPlaceFixture,
	#instVars : [ 'asked' ],
	#category : 'Tessera-Objects-Tests'
}

{ #category : #comparing }
TesseraCountedFixture >> hash [
	20000 timesRepeat: [ ].
	^ super hash
]
