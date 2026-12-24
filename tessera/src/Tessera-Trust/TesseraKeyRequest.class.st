"I am what a machine asks the issuer of its lineage to certify a key by, without a credential that stands (TESSERA §6.5.3): an enrollment (TesseraEnrollment; edition 17 R9.5, ENROLL) or a key rotation (TesseraRotation; R9.6, ROTATE). Both are the canonical bytes tbs of a record that begins with its type code, suite, deployment, lineage, machine and provisioning number and ends with the binding of the connection it is asked on; the bytes are signed by the key they name, each of them in a rotation, and carry a code under the machine's enrollment secret, neither of them in a signed object. fromBytes: tells the two apart by the type code, as a responder does (R9.5, 'Telling the openings apart'). speaksFor:binding: is the issuer's second check of either."
Class {
	#name : #TesseraKeyRequest,
	#superclass : #ValueObject,
	#kind : #abstract,
	#category : 'Tessera-Trust'
}

{ #category : #checking }
TesseraKeyRequest class >> isHead: aRecord [
	"Whether the fields that both requests begin with, and the binding they end with, are well formed: a suite and a lineage, a deployment and a machine as byte strings, a provisioning number of at least 1."
	^ (TesseraTrustRecords isUnsigned: (aRecord at: 2))
		and: [ (aRecord at: 3) class == ByteArray
		and: [ (TesseraTrustRecords isUnsigned: (aRecord at: 4))
		and: [ (aRecord at: 5) class == ByteArray
		and: [ (TesseraTrustRecords isUnsigned: (aRecord at: 6))
		and: [ (aRecord at: 6) >= 1
		and: [ TesseraTrustRecords isIdentity: aRecord last ] ] ] ] ] ]
]

{ #category : #accessing }
TesseraKeyRequest >> binding [
	^ self record last
]

{ #category : #accessing }
TesseraKeyRequest >> deployment [
	^ self record at: 3
]

{ #category : #signatures }
TesseraKeyRequest >> isSignature: aSignature with: aSuite by: aPublicKey [
	"Whether aSignature over my bytes verifies under aPublicKey, with my record's context string."
	^ aSuite verify: aSignature of: self tbs context: (TesseraTrustRecords contextOfType: self record first) publicKey: aPublicKey
]

{ #category : #accessing }
TesseraKeyRequest >> lineage [
	^ self record at: 4
]

{ #category : #accessing }
TesseraKeyRequest >> machineId [
	^ self record at: 5
]

{ #category : #accessing }
TesseraKeyRequest >> provisioning [
	"The provisioning number of the machine's enrollment record."
	^ self record at: 6
]

{ #category : #accessing }
TesseraKeyRequest >> record [
	^ TesseraTce decode: self tbs
]

{ #category : #signatures }
TesseraKeyRequest >> signatureWith: aSuite key: aKeyName [
	"The signature over my bytes by the private key named aKeyName, with my record's context string (R9.2)."
	^ aSuite sign: self tbs context: (TesseraTrustRecords contextOfType: self record first) key: aKeyName
]

{ #category : #checking }
TesseraKeyRequest >> speaksFor: aContext binding: aBinding [
	"Whether my suite, deployment, lineage and machine are those of aContext, a TesseraChannelContext whose initiator is an enrollee, and my binding is the exporter of the connection I came on (R9.5 check 2, R9.6 check 2)."
	| record |
	record := self record.
	^ aContext isEnrollment
		and: [ (record at: 2) = aContext suiteNumber
		and: [ (record at: 3) = aContext deployment
		and: [ (record at: 4) = aContext lineage
		and: [ (record at: 5) = aContext initiator
		and: [ record last = aBinding ] ] ] ] ]
]

{ #category : #accessing }
TesseraKeyRequest >> suiteNumber [
	^ self record at: 2
]

{ #category : #accessing }
TesseraKeyRequest >> tbs [
	"The canonical bytes, which are signed and carry the code (R9.5, R9.6)."
	^ self subclassResponsibility
]

{ #category : #'instance creation' }
TesseraKeyRequest class >> fromBytes: someBytes [
	"The enrollment or the key rotation whose canonical encoding someBytes are, or TesseraTrustRefused: 47 is an enrollment and 49 a rotation, and on any other type the connection is closed (R9.5, 'Telling the openings apart')."
	| record |
	record := someBytes class == ByteArray
		ifTrue: [ [ TesseraTce decode: someBytes ] on: TesseraEncodingError do: [ :e | e return: nil ] ]
		ifFalse: [ nil ].
	(record isArray and: [ record notEmpty ]) ifFalse: [ ^ TesseraTrustRefused new signal: 'malformed: not a request to certify a key' ].
	record first = 47 ifTrue: [ ^ TesseraEnrollment fromRecord: record bytes: someBytes ].
	record first = 49 ifTrue: [ ^ TesseraRotation fromRecord: record bytes: someBytes ].
	^ TesseraTrustRefused new signal: 'malformed: not a request to certify a key'
]
