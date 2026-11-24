"I build and read the object versions of TESSERA edition 16, R3, class side only and pure: OBJ = [1, oid, classOid, shapeVersion, flags, format, named, indexed], flags bit 0 the immutable flag, format 0 named fields only (indexed null), 1 indexable values (an array), 2 bytes (a byte string); named a map from stable field identifier to a value of kinds nil to 6 (and the port's floats), a reference always stored, never qualified; no timeline, home, revision or address. Its checksum is C(TCE(OBJ)). A version that breaks these rules is refused with TesseraEncodingError."
Class {
	#name : #TesseraObjectVersions,
	#superclass : #ValueObject,
	#kind : #abstract,
	#category : 'Tessera-Objects'
}

{ #category : #reading }
TesseraObjectVersions class >> check: aVersion [
	(aVersion isArray and: [ aVersion size = 8 and: [ aVersion first = 1 ] ]) ifFalse: [ ^ self refuse: 'not an object version' ].
	^ aVersion
]

{ #category : #reading }
TesseraObjectVersions class >> checksumOf: aVersion [
	"C(TCE(OBJ)) (R3)."
	^ (TesseraSha384 digestOf: (TesseraTce encode: aVersion)) copyFrom: 1 to: 16
]

{ #category : #reading }
TesseraObjectVersions class >> classOidOf: aVersion [
	^ (self check: aVersion) at: 3
]

{ #category : #reading }
TesseraObjectVersions class >> formatOf: aVersion [
	^ (self check: aVersion) at: 6
]

{ #category : #reading }
TesseraObjectVersions class >> indexedOf: aVersion [
	^ (self check: aVersion) at: 8
]

{ #category : #reading }
TesseraObjectVersions class >> isImmutable: aVersion [
	^ (((self check: aVersion) at: 5) bitAnd: 1) = 1
]

{ #category : #reading }
TesseraObjectVersions class >> namedOf: aVersion [
	^ (self check: aVersion) at: 7
]

{ #category : #building }
TesseraObjectVersions class >> oid: anOid classOid: aClassOid shape: aShape immutable: aBoolean format: aFormat named: aDictionary indexed: anIndexed [
	(anOid class == ByteArray and: [ anOid size = 16 ]) ifFalse: [ ^ self refuse: 'an OID is 16 bytes' ].
	(aClassOid class == ByteArray and: [ aClassOid size = 16 ]) ifFalse: [ ^ self refuse: 'a class OID is 16 bytes' ].
	aFormat = 0 ifTrue: [ anIndexed isNil ifFalse: [ ^ self refuse: 'format 0 has no indexed part' ] ].
	aFormat = 1 ifTrue: [ anIndexed isArray ifFalse: [ ^ self refuse: 'format 1 has an array of values' ] ].
	aFormat = 2 ifTrue: [ anIndexed class == ByteArray ifFalse: [ ^ self refuse: 'format 2 has a byte string' ] ].
	(aFormat between: 0 and: 2) ifFalse: [ ^ self refuse: 'no format ' , aFormat printString ].
	^ { 1. anOid. aClassOid. aShape. (aBoolean ifTrue: [ 1 ] ifFalse: [ 0 ]). aFormat. aDictionary. anIndexed }
]

{ #category : #reading }
TesseraObjectVersions class >> oidOf: aVersion [
	^ (self check: aVersion) at: 2
]

{ #category : #errors }
TesseraObjectVersions class >> refuse: aString [
	^ TesseraEncodingError new signal: 'R3 refuses: ' , aString
]

{ #category : #reading }
TesseraObjectVersions class >> shapeOf: aVersion [
	^ (self check: aVersion) at: 4
]
