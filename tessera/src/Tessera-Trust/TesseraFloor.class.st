"I am TESSERA's floor (§6.5.3; edition 16 R9.3, FLOOR): the issuer's signed statement of the lowest credential epoch still accepted, the credentials revoked and the suites retired, with a sequence that orders floors of one epoch. I keep the signed object's bytes. refuses: answers whether a credential falls below me — an epoch under mine, an identity I revoke, a suite I retire — which closes a secure channel and drops what staging verified under it (§1.2, rule 5); supersedes: whether I replace another floor a machine holds (a higher epoch, or the same epoch and a higher sequence)."
Class {
	#name : #TesseraFloor,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #signed ],
	#equalityKey : [ #signed ],
	#category : 'Tessera-Trust'
}

{ #category : #'instance creation' }
TesseraFloor class >> fromSigned: someBytes [
	| record |
	record := TesseraTce decode: (TesseraTrustRecords partsOfSigned: someBytes) first.
	(record isArray and: [ record size = 8 and: [ record first = 43 ] ]) ifFalse: [ ^ TesseraTrustRefused new signal: 'malformed: not a floor' ].
	^ self basicNew setSigned: someBytes; complete
]

{ #category : #accessing }
TesseraFloor >> epoch [
	^ self record at: 6
]

{ #category : #accessing }
TesseraFloor >> record [
	^ TesseraTce decode: (TesseraTrustRecords partsOfSigned: signed) first
]

{ #category : #testing }
TesseraFloor >> refuses: aCredential [
	^ aCredential epoch < self epoch
		or: [ (self revoked includes: aCredential identity)
		or: [ self retiredSuites includes: aCredential suiteNumber ] ]
]

{ #category : #accessing }
TesseraFloor >> retiredSuites [
	^ self record at: 8
]

{ #category : #accessing }
TesseraFloor >> revoked [
	^ self record at: 7
]

{ #category : #accessing }
TesseraFloor >> sequence [
	^ self record at: 5
]

{ #category : #initialization }
TesseraFloor >> setSigned: someBytes [
	signed := someBytes
]

{ #category : #accessing }
TesseraFloor >> signed [
	^ signed
]

{ #category : #testing }
TesseraFloor >> supersedes: aFloor [
	^ self epoch > aFloor epoch or: [ self epoch = aFloor epoch and: [ self sequence > aFloor sequence ] ]
]

{ #category : #verifying }
TesseraFloor >> verifiedBy: aSuite issuerKey: aPublicKey [
	aSuite recordOfSigned: signed publicKey: aPublicKey.
	^ self
]

{ #category : #testing }
TesseraFloor >> refusesRecord: aVerificationRecord [
	"Whether I refuse the credential that aVerificationRecord names (§1.2 rule 5, 'Verification records': 'A staged entry whose record names a credential that the leader's floor now refuses is dropped'; 'When the floor refuses one'): its epoch under mine, or its identity one I revoke. A record keeps no suite (it holds the credential's identity and epoch, R9.3), so a suite I retire is not seen here; under the open suite (TS-0) there is one (TM7; TM5's slice 5e4b)."
	^ aVerificationRecord epoch < self epoch
		or: [ self revoked includes: aVerificationRecord credential ]
]
