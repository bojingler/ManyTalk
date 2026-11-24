"I am a block as a value (edition 16 R2, value kind 9): the 48-byte identity of its code (H of its canonical code description; on ManyTalk ADR-T01 G item 1 says how it is formed) and its captured inputs, in order. Since a value's fields must be values to compare as one, I keep the inputs as the canonical bytes of their structures (encodedInputs) and answer them decoded (inputs). My structure is [9, codeIdentity, [input, ...]]."
Class {
	#name : #TesseraBlockValue,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #codeIdentity, #encodedInputs ],
	#equalityKey : [ #codeIdentity, #encodedInputs ],
	#category : 'Tessera-Encoding'
}

{ #category : #'instance creation' }
TesseraBlockValue class >> codeIdentity: aByteArray inputStructures: anArray [
	(aByteArray class == ByteArray and: [ aByteArray size = 48 ]) ifFalse: [ ^ TesseraEncodingError new signal: 'a code identity is 48 bytes' ].
	^ self basicNew setCodeIdentity: aByteArray encodedInputs: (TesseraTce encode: anArray); complete
]

{ #category : #'instance creation' }
TesseraBlockValue class >> codeIdentity: aByteArray inputs: anArray [
	^ self codeIdentity: aByteArray inputStructures: (anArray collect: [ :each | TesseraValues structureOf: each ]) asArray
]

{ #category : #accessing }
TesseraBlockValue >> codeIdentity [
	^ codeIdentity
]

{ #category : #accessing }
TesseraBlockValue >> inputs [
	^ ((TesseraTce decode: encodedInputs) collect: [ :each | TesseraValues valueOf: each ]) asArray asReadOnlyCopy
]

{ #category : #initialization }
TesseraBlockValue >> setCodeIdentity: aByteArray encodedInputs: someBytes [
	codeIdentity := aByteArray.
	encodedInputs := someBytes
]

{ #category : #encoding }
TesseraBlockValue >> tesseraStructure [
	^ { 9. codeIdentity. TesseraTce decode: encodedInputs }
]
