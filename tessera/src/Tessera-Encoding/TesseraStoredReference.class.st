"I am TESSERA's stored reference (§1.1.1; edition 16 R2, value kind 6): a bare 16-byte OID, the form a reference has in an object's field, resolved in the timeline of the turn or query that loads it. I appear in object versions (R3) and code literals only. My structure is [6, oid]. Inside the image a stored reference is a resident or a stand-in (ADR-T01 D); I am its form in an encoding, and the form a field of a home keeps of an object of another home (TesseraObjectCodec valueOf:). Inside a transaction a send to me reaches that object as a stand-in's does, decided by the turn from what was staged for it (Tessera-Homes' extension, doesNotUnderstand: and isDeeplyImmutable; TM5's slice 5b4)."
Class {
	#name : #TesseraStoredReference,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #oid ],
	#equalityKey : [ #oid ],
	#category : 'Tessera-Encoding'
}

{ #category : #'instance creation' }
TesseraStoredReference class >> oid: aByteArray [
	(aByteArray class == ByteArray and: [ aByteArray size = 16 ]) ifFalse: [ ^ TesseraEncodingError new signal: 'an OID is 16 bytes' ].
	^ self basicNew setOid: aByteArray; complete
]

{ #category : #accessing }
TesseraStoredReference >> oid [
	^ oid
]

{ #category : #initialization }
TesseraStoredReference >> setOid: aByteArray [
	oid := aByteArray
]

{ #category : #encoding }
TesseraStoredReference >> tesseraStructure [
	^ { 6. oid }
]
