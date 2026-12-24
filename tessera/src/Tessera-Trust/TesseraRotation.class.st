"I am a machine's request to rotate its key (TESSERA §6.5.3; edition 16 R9.6, ROTATE): beside what every request to certify a key says (TesseraKeyRequest), the certified key as the machine knows it, the new key it made, and the 16-byte identifier of the rotation order that names the machine. I keep the record's canonical bytes, tbs, which both keys sign, the old one's signature first, and the machine's enrollment secret covers."
Class {
	#name : #TesseraRotation,
	#superclass : #TesseraKeyRequest,
	#kind : #value,
	#fields : [ #tbs ],
	#equalityKey : [ #tbs ],
	#category : 'Tessera-Trust'
}

{ #category : #'instance creation' }
TesseraRotation class >> fromRecord: aRecord bytes: someBytes [
	"The key rotation aRecord states, someBytes its canonical encoding, or TesseraTrustRefused."
	(aRecord size = 10
		and: [ aRecord first = 49
		and: [ (self isHead: aRecord)
		and: [ (TesseraTrustRecords isPublicKey: (aRecord at: 7))
		and: [ (TesseraTrustRecords isPublicKey: (aRecord at: 8))
		and: [ (aRecord at: 9) class == ByteArray and: [ (aRecord at: 9) size = 16 ] ] ] ] ] ])
		ifFalse: [ ^ TesseraTrustRefused new signal: 'malformed: not a rotation request' ].
	^ self basicNew setTbs: someBytes; complete
]

{ #category : #'instance creation' }
TesseraRotation class >> of: aStructure [
	"The request a ROTATE structure states (TesseraTrustRecords rotationSuite:deployment:lineage:machine:provisioning:oldKey:newKey:order:binding:)."
	^ self fromRecord: aStructure bytes: (TesseraTce encode: aStructure)
]

{ #category : #accessing }
TesseraRotation >> newPublicKey [
	^ self record at: 8
]

{ #category : #accessing }
TesseraRotation >> oldPublicKey [
	^ self record at: 7
]

{ #category : #accessing }
TesseraRotation >> order [
	"The rotation order's identifier, 16 bytes."
	^ self record at: 9
]

{ #category : #initialization }
TesseraRotation >> setTbs: someBytes [
	tbs := someBytes
]

{ #category : #accessing }
TesseraRotation >> tbs [
	^ tbs
]
