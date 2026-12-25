"I build and read the object versions of TESSERA edition 17, R3, class side only and pure: OBJ = [1, oid, classOid, shapeVersion, flags, format, named, indexed], flags bit 0 the immutable flag, format 0 named fields only (indexed null), 1 indexable values (an array), 2 bytes (a byte string); named a map from stable field identifier to a value of kinds nil to 6 (and the port's floats), a reference always stored, never qualified; no timeline, home, revision or address. Its checksum is C(TCE(OBJ)). A version that breaks these rules is refused with TesseraEncodingError."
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
TesseraObjectVersions class >> checkForeign: aVersion [
	"aVersion, which another machine sent, once each of its fields is of its kind (R3); TesseraEncodingError otherwise. What this home encoded itself needs check: alone."
	| format indexed |
	self check: aVersion.
	((self isOid: (aVersion at: 2)) and: [ self isOid: (aVersion at: 3) ]) ifFalse: [ ^ self refuse: 'an OID is 16 bytes' ].
	((aVersion at: 4) isInteger and: [ (aVersion at: 4) >= 0 and: [ (aVersion at: 5) = 0 or: [ (aVersion at: 5) = 1 ] ] ]) ifFalse: [ ^ self refuse: 'a shape or a flag of another kind' ].
	(aVersion at: 7) class == Dictionary ifFalse: [ ^ self refuse: 'named fields that are no map' ].
	format := aVersion at: 6.
	indexed := aVersion at: 8.
	((format = 0 and: [ indexed isNil ]) or: [ (format = 1 and: [ indexed isArray ]) or: [ format = 2 and: [ indexed class == ByteArray ] ] ])
		ifFalse: [ ^ self refuse: 'an indexed part that is not its format''s' ].
	((aVersion at: 7) values allSatisfy: [ :each | self isReadable: each ]) ifFalse: [ ^ self refuse: 'a field that holds no value' ].
	(format = 1 and: [ (indexed allSatisfy: [ :each | self isReadable: each ]) not ]) ifTrue: [ ^ self refuse: 'an indexed value that is none' ].
	^ aVersion
]

{ #category : #reading }
TesseraObjectVersions class >> isOid: anObject [
	^ anObject class == ByteArray and: [ anObject size = 16 ]
]

{ #category : #reading }
TesseraObjectVersions class >> isReadable: aValue [
	"Whether referencesIn:into: can walk aValue: a stored reference names an OID, and a tuple holds an array of such values."
	(aValue isArray and: [ aValue notEmpty ]) ifFalse: [ ^ true ].
	aValue first = 6 ifTrue: [ ^ aValue size = 2 and: [ self isOid: (aValue at: 2) ] ].
	aValue first = 5 ifTrue: [ ^ aValue size = 2 and: [ (aValue at: 2) isArray and: [ (aValue at: 2) allSatisfy: [ :each | self isReadable: each ] ] ] ].
	^ true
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

{ #category : #reading }
TesseraObjectVersions class >> referencesOf: aVersion [
	"The OIDs aVersion's stored references [6, oid] name, each once, in canonical order: the named fields in ascending order of their identifiers' canonical bytes (R0's order of a map), then the indexed values in order, a tuple's elements in order where a value is one — so that a supplier's breadth-first walk of a closure is the same at every replica (§1.2 rule 5)."
	| named found |
	named := self namedOf: aVersion.
	found := OrderedCollection new.
	((named keys asArray collect: [ :each | { TesseraTce encode: each. each } ])
		sorted: [ :a :b | (TesseraRecords isBytes: b first before: a first) not ])
			do: [ :pair | self referencesIn: (named at: pair last) into: found ].
	(self formatOf: aVersion) = 1 ifTrue: [ (self indexedOf: aVersion) do: [ :each | self referencesIn: each into: found ] ].
	^ found asArray
]

{ #category : #reading }
TesseraObjectVersions class >> referencesIn: aValue into: aCollection [
	"Add the OID of a stored reference, or of each one a tuple holds, unless aCollection has it."
	(aValue isArray and: [ aValue notEmpty ]) ifFalse: [ ^ aCollection ].
	aValue first = 6 ifTrue: [
		(aCollection includes: (aValue at: 2)) ifFalse: [ aCollection add: (aValue at: 2) ].
		^ aCollection ].
	aValue first = 5 ifTrue: [ (aValue at: 2) do: [ :each | self referencesIn: each into: aCollection ] ].
	^ aCollection
]
