"I am a machine's request to enroll (TESSERA §6.5.3; edition 17 R9.5, ENROLL): beside what every request to certify a key says (TesseraKeyRequest), the public key of the key pair the machine made itself. I keep the record's canonical bytes, tbs, which that key signs and the machine's enrollment secret covers."
Class {
	#name : #TesseraEnrollment,
	#superclass : #TesseraKeyRequest,
	#kind : #value,
	#fields : [ #tbs ],
	#equalityKey : [ #tbs ],
	#category : 'Tessera-Trust'
}

{ #category : #'instance creation' }
TesseraEnrollment class >> fromRecord: aRecord bytes: someBytes [
	"The enrollment aRecord states, someBytes its canonical encoding, or TesseraTrustRefused."
	(aRecord size = 8 and: [ aRecord first = 47 and: [ (self isHead: aRecord) and: [ TesseraTrustRecords isPublicKey: (aRecord at: 7) ] ] ])
		ifFalse: [ ^ TesseraTrustRefused new signal: 'malformed: not an enrollment request' ].
	^ self basicNew setTbs: someBytes; complete
]

{ #category : #'instance creation' }
TesseraEnrollment class >> of: aStructure [
	"The request an ENROLL structure states (TesseraTrustRecords enrollmentSuite:deployment:lineage:machine:provisioning:publicKey:binding:)."
	^ self fromRecord: aStructure bytes: (TesseraTce encode: aStructure)
]

{ #category : #accessing }
TesseraEnrollment >> publicKey [
	"The key to be certified: new at the first enrollment under a provisioning number, the record's certified key after that (R9.5 check 6)."
	^ self record at: 7
]

{ #category : #initialization }
TesseraEnrollment >> setTbs: someBytes [
	tbs := someBytes
]

{ #category : #accessing }
TesseraEnrollment >> tbs [
	^ tbs
]
