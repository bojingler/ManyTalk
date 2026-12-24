"I am a machine credential of TESSERA (§6.5.3; edition 16 R9.3, MCRED): the signed object [tbs, signature] in which the issuer of a lineage certifies a machine's key, its credential epoch and its roles. I keep exactly those bytes (signed) and answer the record's parts from them; my identity is H(tbs). fromSigned: refuses what is not a well-formed MCRED; verifiedBy:issuerKey: checks the issuer's signature under a suite. Whether a floor still accepts me is the floor's question (TesseraFloor refuses:)."
Class {
	#name : #TesseraCredential,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #signed ],
	#equalityKey : [ #signed ],
	#category : 'Tessera-Trust'
}

{ #category : #'instance creation' }
TesseraCredential class >> fromSigned: someBytes [
	"The credential someBytes sign, or TesseraTrustRefused where they are not a well-formed MCRED (R9.3): the deployment and the machine byte strings, the epoch unsigned, each role one of R9.3's with its scope, none of them the enrollee's (R9.5), the roles sorted by their encoding and none twice, and a public key."
	| record roles |
	record := TesseraTce decode: (TesseraTrustRecords partsOfSigned: someBytes) first.
	(record isArray and: [ record size = 8 and: [ record first = 42 ] ]) ifFalse: [ ^ TesseraTrustRefused new signal: 'malformed: not a machine credential' ].
	((record at: 3) class == ByteArray and: [ (record at: 6) class == ByteArray and: [ (TesseraTrustRecords isUnsigned: (record at: 5)) and: [ TesseraTrustRecords isPublicKey: (record at: 8) ] ] ])
		ifFalse: [ ^ TesseraTrustRefused new signal: 'malformed: a credential without a deployment, an epoch, a machine or a key' ].
	roles := record at: 7.
	(roles isArray and: [ roles allSatisfy: [ :each | TesseraTrustRecords isRole: each ] ]) ifFalse: [ ^ TesseraTrustRefused new signal: 'malformed: a credential with roles that are none' ].
	(roles anySatisfy: [ :role | role first = 8 ]) ifTrue: [ ^ TesseraTrustRefused new signal: 'malformed: a credential with role 8, the enrollee' ].
	(TesseraTrustRecords isAscending: roles) ifFalse: [ ^ TesseraTrustRefused new signal: 'malformed: roles not sorted by their encoding' ].
	^ self basicNew setSigned: someBytes; complete
]

{ #category : #accessing }
TesseraCredential >> deployment [
	^ self record at: 3
]

{ #category : #accessing }
TesseraCredential >> epoch [
	^ self record at: 5
]

{ #category : #testing }
TesseraCredential >> hasRoleKind: aKind scope: aScope [
	"Whether I hold role aKind; for a replica (1) or a caller (7) the scope must be aScope too."
	^ self roles anySatisfy: [ :role |
		role first = aKind and: [ (aKind = 1 or: [ aKind = 7 ]) not or: [ (role at: 2) = aScope ] ] ]
]

{ #category : #accessing }
TesseraCredential >> identity [
	"H(tbs) (R9.3)."
	^ TesseraSha384 digestOf: self tbs
]

{ #category : #accessing }
TesseraCredential >> lineage [
	^ self record at: 4
]

{ #category : #accessing }
TesseraCredential >> machineId [
	^ self record at: 6
]

{ #category : #accessing }
TesseraCredential >> publicKey [
	^ self record at: 8
]

{ #category : #accessing }
TesseraCredential >> record [
	^ TesseraTce decode: self tbs
]

{ #category : #accessing }
TesseraCredential >> roles [
	^ self record at: 7
]

{ #category : #initialization }
TesseraCredential >> setSigned: someBytes [
	signed := someBytes
]

{ #category : #accessing }
TesseraCredential >> signed [
	^ signed
]

{ #category : #accessing }
TesseraCredential >> suiteNumber [
	^ self record at: 2
]

{ #category : #accessing }
TesseraCredential >> tbs [
	^ (TesseraTrustRecords partsOfSigned: signed) first
]

{ #category : #verifying }
TesseraCredential >> verifiedBy: aSuite issuerKey: aPublicKey [
	"Myself, once the issuer's signature verifies; TesseraTrustRefused otherwise."
	aSuite recordOfSigned: signed publicKey: aPublicKey.
	^ self
]
