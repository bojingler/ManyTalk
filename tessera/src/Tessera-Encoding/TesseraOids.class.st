"I give the port's layout of TESSERA's 128-bit OIDs and effect IDs (§1.1.1; ADR-T01 B.4), class side only and pure: the upper 64 bits name the home, the lower 64 bits are a serial within it, so an OID names its home without a lookup, as the range reservation record would (§1.1.2: the mapping of an OID to its home never changes and may be cached). The identity authority reserves serials of a home in ranges, and a home allocates only from what is reserved to it. An OID is a 16-byte ByteArray, big-endian."
Class {
	#name : #TesseraOids,
	#superclass : #ValueObject,
	#kind : #abstract,
	#category : 'Tessera-Encoding'
}

{ #category : #converting }
TesseraOids class >> bytesOf: anInteger [
	"Sixteen big-endian bytes."
	| buffer |
	(anInteger >= 0 and: [ anInteger < (1 bitShift: 128) ]) ifFalse: [ ^ TesseraEncodingError new signal: 'an OID is a 128-bit unsigned Integer' ].
	buffer := ByteBuffer new: 16.
	1 to: 16 do: [ :i | buffer at: i put: ((anInteger bitShift: (16 - i) * -8) bitAnd: 255) ].
	^ buffer asByteArray
]

{ #category : #converting }
TesseraOids class >> homeOf: anOid [
	"The home of anOid, its upper 64 bits (§1.1.1; ADR-T01 B.4): read from its first eight bytes alone, at less than half the steps of the whole integer, since a staging asks it of every OID it fetches and awaits (TM5's slice 5e5c)."
	| var home |
	(anOid class == ByteArray and: [ anOid size = 16 ]) ifFalse: [ ^ TesseraEncodingError new signal: 'an OID is 16 bytes' ].
	home := 0.
	1 to: 8 do: [ :i | home := (home bitShift: 8) + (anOid at: i) ].
	^ home
]

{ #category : #converting }
TesseraOids class >> integerOf: anOid [
	(anOid class == ByteArray and: [ anOid size = 16 ]) ifFalse: [ ^ TesseraEncodingError new signal: 'an OID is 16 bytes' ].
	^ anOid inject: 0 into: [ :sum :byte | (sum bitShift: 8) + byte ]
]

{ #category : #converting }
TesseraOids class >> oidOfHome: aHome serial: aSerial [
	^ self bytesOf: (aHome bitShift: 64) + aSerial
]

{ #category : #converting }
TesseraOids class >> serialOf: anOid [
	^ (self integerOf: anOid) bitAnd: 18446744073709551615
]
