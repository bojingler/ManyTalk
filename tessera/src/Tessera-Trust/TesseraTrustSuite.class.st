"I am the seam of TESSERA's trust suite (§6.5.2; ADR-T01 H): what every caller signs, verifies and digests through, so that the suite can be replaced without changing them. digest: is H (SHA-384 under TS-1 and here, R0) and checksum: its first 16 bytes, C; sign:context:privateKey: and verify:of:context:publicKey: are the suite's own, with the context string of the record's kind (R9.2), the message never hashed before it is signed; signRecord:privateKey: answers a signed object [tbs, signature] and recordOfSigned:publicKey: the record it verifies, or TesseraTrustRefused. My subclasses: TesseraOpenSuite (TS-0, the stub) now, TS-1 in TM7."
Class {
	#name : #TesseraTrustSuite,
	#superclass : #ValueObject,
	#kind : #abstract,
	#category : 'Tessera-Trust'
}

{ #category : #digests }
TesseraTrustSuite >> checksum: aByteArray [
	"C (R0): the first 16 bytes of H, which detects faults and carries no authenticity."
	^ (self digest: aByteArray) copyFrom: 1 to: 16
]

{ #category : #digests }
TesseraTrustSuite >> digest: aByteArray [
	"H (R0)."
	^ TesseraSha384 digestOf: aByteArray
]

{ #category : #'signed objects' }
TesseraTrustSuite >> recordOfSigned: someBytes publicKey: aPublicKey [
	"The record a signed object carries, once its signature verifies under aPublicKey; TesseraTrustRefused otherwise."
	| parts record |
	parts := TesseraTrustRecords partsOfSigned: someBytes.
	record := [ TesseraTce decode: parts first ] on: TesseraEncodingError do: [ :e | e return: nil ].
	(record isArray and: [ record notEmpty ]) ifFalse: [ ^ TesseraTrustRefused new signal: 'malformed: a tbs that is no record' ].
	(self verify: (parts at: 2) of: parts first context: (TesseraTrustRecords contextOfType: record first) publicKey: aPublicKey)
		ifFalse: [ ^ TesseraTrustRefused new signal: 'a signature that does not verify' ].
	^ record
]

{ #category : #signatures }
TesseraTrustSuite >> sign: aTbs context: aContextString privateKey: aPrivateKey [
	^ self subclassResponsibility
]

{ #category : #'signed objects' }
TesseraTrustSuite >> signRecord: aStructure privateKey: aPrivateKey [
	"The signed object of a record of R9.3 (R9.2)."
	| tbs |
	tbs := TesseraTce encode: aStructure.
	^ TesseraTrustRecords
		signed: tbs
		signature: (self sign: tbs context: (TesseraTrustRecords contextOfType: aStructure first) privateKey: aPrivateKey)
]

{ #category : #identity }
TesseraTrustSuite >> suiteNumber [
	^ self subclassResponsibility
]

{ #category : #signatures }
TesseraTrustSuite >> verify: aSignature of: aTbs context: aContextString publicKey: aPublicKey [
	^ self subclassResponsibility
]
