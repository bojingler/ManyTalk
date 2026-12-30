"A fixture of Tessera-Homes-Tests: a declared value that says of itself what one question of the encoding would ask for — with #isNil, #isString and so on, or #kindOf for everything that isKindOf: may be asked, #standIn for that and isRemote, #structure for a structure of its own, #class for a class that is not its own, #classNumber, #classNil and #classFails for no class at all, #isValueNumber for an isValue that answers no Boolean — and is none of it (TesseraRequestsTest >> testOnlyTheClassesNamedCross). It understands what would be asked of it next, so that nothing but its class gives it away."
Class {
	#name : #TesseraLabelFixture,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #text, #claim ],
	#equalityKey : [ #text, #claim ],
	#category : 'Tessera-Homes-Tests'
}

{ #category : #'instance creation' }
TesseraLabelFixture class >> claiming: aSymbol [
	^ self basicNew setText: 'widget' claim: aSymbol; complete
]

{ #category : #initialization }
TesseraLabelFixture >> setText: aString claim: aSymbol [
	text := aString.
	claim := aSymbol
]

{ #category : #testing }
TesseraLabelFixture >> isNil [
	^ claim == #isNil
]

{ #category : #testing }
TesseraLabelFixture >> isString [
	^ claim == #isString
]

{ #category : #testing }
TesseraLabelFixture >> isArray [
	^ claim == #isArray
]

{ #category : #testing }
TesseraLabelFixture >> isSymbol [
	^ claim == #isSymbol
]

{ #category : #testing }
TesseraLabelFixture >> isCharacter [
	^ claim == #isCharacter
]

{ #category : #testing }
TesseraLabelFixture >> isInteger [
	^ claim == #isInteger
]

{ #category : #testing }
TesseraLabelFixture >> isRemote [
	^ claim == #isRemote or: [ claim == #standIn ]
]

{ #category : #testing }
TesseraLabelFixture >> isKindOf: aClass [
	^ claim == #kindOf or: [ claim == #standIn ]
]

{ #category : #testing }
TesseraLabelFixture >> isValue [
	^ claim == #isValueNumber ifTrue: [ 5 ] ifFalse: [ true ]
]

{ #category : #testing }
TesseraLabelFixture >> respondsTo: aSelector [
	^ claim == #structure
]

{ #category : #accessing }
TesseraLabelFixture >> class [
	claim == #class ifTrue: [ ^ TesseraStoredReference ].
	claim == #classNumber ifTrue: [ ^ 5 ].
	claim == #classNil ifTrue: [ ^ nil ].
	claim == #classFails ifTrue: [ ^ Error signal: 'who asks?' ].
	^ super class
]

{ #category : #accessing }
TesseraLabelFixture >> tesseraStructure [
	^ 5
]

{ #category : #accessing }
TesseraLabelFixture >> ieeeBytes [
	^ 1.5 ieeeBytes
]

{ #category : #accessing }
TesseraLabelFixture >> timeline [
	^ 1
]

{ #category : #accessing }
TesseraLabelFixture >> oid [
	^ #[1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16]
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
