"Fixture: an abstract value class that declares a field, with a constraint (§1.7.1, §1.7.2,
§1.9.2). ConformanceBareQuantity adds none, ConformanceCount one more, and ConformanceNotedCount a key of its own: the classes with
which ValueEqualityTest, and the tests that read the header of every class back, meet inherited
representation fields."
Class {
	#name : #ConformanceQuantity,
	#superclass : #ValueObject,
	#kind : #abstract,
	#fields : [ #unit ],
	#constraints : { #unit : #value },
	#category : 'Conformance-Values'
}

{ #category : #initialization }
ConformanceQuantity >> setUnit: aSymbol [
	unit := aSymbol
]

{ #category : #accessing }
ConformanceQuantity >> unit [
	^ unit
]
