"I am a signed statement of TESSERA (§6.5.5; edition 17 R9.3, STMT): a machine's signed claim of a type — a session issued, closed or certified, a code manifest published, a lease of mechanism 3, staged objects and facts — about a subject [timelineId, homeId, group], fenced by [kind, value], with a body. I keep the signed object's bytes. verifiedWith:signer:floor:roleKind: checks that the signer is the credential I name, that I speak for its suite, deployment and lineage, that the floor does not refuse it, that it holds the role my type needs (for a replica, of the group I speak of), and that its signature verifies under the suite; it answers the TesseraVerificationRecord that staging keeps, or signals TesseraTrustRefused."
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
	"The statement someBytes sign, or TesseraTrustRefused where they carry no STMT (R9.3)."
	| record |
	record := TesseraTrustRecords recordOfType: 44 size: 9 elements: someBytes size inSigned: someBytes.
	((record at: 7) isArray and: [ (record at: 7) size = 3 and: [ (record at: 8) isArray and: [ (record at: 8) size = 2 ] ] ])
		ifFalse: [ ^ TesseraTrustRefused new signal: 'malformed: a statement without a subject of three or a fence of two' ].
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
	"The verification record of what I state, once I verify as a statement of aCredential's machine in role aRoleKind (§6.5.5, 'Verification'; R9.3), TesseraTrustRefused otherwise: aCredential is the one I name; I speak for its suite, deployment and lineage and for no other, since a credential of one lineage certifies nothing in another; aFloor accepts it; it holds the role, a replica's for the group I speak of; and its signature over me verifies. That aCredential itself verifies under the issuer's key is the caller's to have checked (TesseraCredential verifiedBy:issuerKey:)."
	| record |
	record := self record.
	(record at: 6) = aCredential identity ifFalse: [ ^ TesseraTrustRefused new signal: 'a statement signed by another credential than the one given' ].
	((record at: 2) = aCredential suiteNumber and: [ (record at: 3) = aCredential deployment and: [ (record at: 4) = aCredential lineage ] ])
		ifFalse: [ ^ TesseraTrustRefused new signal: 'a statement for another suite, deployment or lineage than its signer''s' ].
	(aFloor refuses: aCredential) ifTrue: [ ^ TesseraTrustRefused new signal: 'the floor refuses the signer''s credential' ].
	(aCredential hasRoleKind: aRoleKind scope: ((record at: 7) at: 3)) ifFalse: [ ^ TesseraTrustRefused new signal: 'a signer without the role ' , aRoleKind printString ].
	aSuite recordOfSigned: signed publicKey: aCredential publicKey.
	^ TesseraVerificationRecord
		credential: aCredential identity
		suite: aCredential suiteNumber
		epoch: aCredential epoch
		lineage: (record at: 4)
		timeline: ((record at: 7) at: 1)
		position: ((record at: 8) at: 2)
]
