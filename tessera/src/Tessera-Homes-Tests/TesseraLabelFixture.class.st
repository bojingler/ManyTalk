"A fixture of Tessera-Homes-Tests: a declared value that answers true to isString, isArray and isInteger and is none of them (TesseraRequestsTest >> testOnlyTheClassesNamedCross). It understands what the encoding would ask of a String, so that nothing but its class gives it away."
Class {
	#name : #TesseraLabelFixture,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #text ],
	#equalityKey : [ #text ],
	#category : 'Tessera-Homes-Tests'
}

{ #category : #'instance creation' }
TesseraLabelFixture class >> on: aString [
	^ self basicNew setText: aString; complete
]

{ #category : #initialization }
TesseraLabelFixture >> setText: aString [
	text := aString
]

{ #category : #testing }
TesseraLabelFixture >> isString [
	^ true
]

{ #category : #testing }
TesseraLabelFixture >> isArray [
	^ true
]

{ #category : #testing }
TesseraLabelFixture >> isSymbol [
	^ true
]

{ #category : #testing }
TesseraLabelFixture >> isCharacter [
	^ true
]

{ #category : #testing }
TesseraLabelFixture >> isInteger [
	^ true
]

{ #category : #accessing }
TesseraLabelFixture >> abs [
	^ 0
]

{ #category : #accessing }
TesseraLabelFixture >> asInteger [
	^ 97
]

{ #category : #accessing }
TesseraLabelFixture >> size [
	^ text size
]

{ #category : #accessing }
TesseraLabelFixture >> utf8Encoded [
	^ text utf8Encoded
]

{ #category : #enumerating }
TesseraLabelFixture >> do: aBlock [
	text do: aBlock
]

{ #category : #enumerating }
TesseraLabelFixture >> collect: aBlock [
	^ { text } collect: aBlock
]
