"I am a signed statement of TESSERA (§6.5.5; edition 16 R9.3, STMT): a machine's signed claim of a type — a session issued, closed or certified, a code manifest published, a lease of mechanism 3, staged objects and facts — about a subject [timelineId, homeId, group], fenced by [kind, value], with a body. I keep the signed object's bytes. verifiedWith:signer:floor:roleKind: checks that the signer is the credential I name, that the floor does not refuse it, that it holds the role my type needs (for a replica, of the group I speak of), and that its signature verifies under the suite; it answers the TesseraVerificationRecord that staging keeps, or signals TesseraTrustRefused."
Class {
	#name : #TesseraStatement,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #signed ],
	#equalityKey : [ #signed ],
	#category : 'Tessera-Trust'
}

{ #category : #'instance creation' }
TesseraStatement class >> fromSigned: someBytes [
	| record |
	record := TesseraTce decode: (TesseraTrustRecords partsOfSigned: someBytes) first.
	(record isArray and: [ record size = 9 and: [ record first = 44 ] ]) ifFalse: [ ^ TesseraTrustRefused new signal: 'malformed: not a signed statement' ].
	^ self basicNew setSigned: someBytes; complete
]

{ #category : #accessing }
TesseraStatement >> body [
	^ self record at: 9
]

{ #category : #accessing }
TesseraStatement >> fence [
	^ self record at: 8
]

{ #category : #accessing }
TesseraStatement >> lineage [
	^ self record at: 4
]

{ #category : #accessing }
TesseraStatement >> record [
	^ TesseraTce decode: (TesseraTrustRecords partsOfSigned: signed) first
]

{ #category : #initialization }
TesseraStatement >> setSigned: someBytes [
	signed := someBytes
]

{ #category : #accessing }
TesseraStatement >> signed [
	^ signed
]

{ #category : #accessing }
TesseraStatement >> signerIdentity [
	^ self record at: 6
]

{ #category : #accessing }
TesseraStatement >> statementType [
	^ self record at: 5
]

{ #category : #accessing }
TesseraStatement >> subject [
	^ self record at: 7
]

{ #category : #verifying }
TesseraStatement >> verifiedWith: aSuite signer: aCredential floor: aFloor roleKind: aRoleKind [
	| record |
	record := self record.
	(record at: 6) = aCredential identity ifFalse: [ ^ TesseraTrustRefused new signal: 'a statement signed by another credential than the one given' ].
	(aFloor refuses: aCredential) ifTrue: [ ^ TesseraTrustRefused new signal: 'the floor refuses the signer''s credential' ].
	(aCredential hasRoleKind: aRoleKind scope: ((record at: 7) at: 3)) ifFalse: [ ^ TesseraTrustRefused new signal: 'a signer without the role ' , aRoleKind printString ].
	aSuite recordOfSigned: signed publicKey: aCredential publicKey.
	^ TesseraVerificationRecord
		credential: aCredential identity
		epoch: aCredential epoch
		lineage: (record at: 4)
		timeline: ((record at: 7) at: 1)
		position: ((record at: 8) at: 2)
]
