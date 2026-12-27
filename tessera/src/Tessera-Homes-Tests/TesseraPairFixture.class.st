"A fixture of Tessera-Homes-Tests: a declared value of two fields, which may hold any object (TesseraRequestsTest >> testAValueIsAsImmutableAsWhatItHolds). No home keeps one in a field (T6)."
Class {
	#name : #TesseraPairFixture,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #first, #second ],
	#equalityKey : [ #first, #second ],
	#category : 'Tessera-Homes-Tests'
}

{ #category : #'instance creation' }
TesseraPairFixture class >> first: anObject second: anotherObject [
	^ self basicNew setFirst: anObject second: anotherObject; complete
]

{ #category : #initialization }
TesseraPairFixture >> setFirst: anObject second: anotherObject [
	first := anObject.
	second := anotherObject
]
