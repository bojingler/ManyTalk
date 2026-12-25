"I am TESSERA's floor (§6.5.3; edition 17 R9.3, FLOOR): the issuer's signed statement of the lowest credential epoch still accepted in one lineage of a deployment, the credentials revoked and the suites retired, with a sequence that the issuer raises with every statement it signs. I keep the signed object's bytes and, decoded once, the record they hold; fromSigned: refuses what is not well formed, a list over the profile's bound among it. refuses: answers whether a credential does not stand at me — another deployment's or lineage's, an epoch under mine, an identity I revoke, a suite I retire —, which closes a secure channel; refusesRecord: the same of the credential a verification record names, which drops what staging verified under it (§1.2, rule 5). Floors are ordered by their sequence alone (supersedes:). replacing: is the rule of a machine that holds a floor and meets me: it ignores me where my sequence is not higher, refuses me where I lower the epoch, withdraw a revocation at the same epoch or accept a retired suite again, and otherwise installs me whole."
Class {
	#name : #TesseraFloor,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #signed, #record ],
	#equalityKey : [ #signed ],
	#category : 'Tessera-Trust'
}

{ #category : #'instance creation' }
TesseraFloor class >> fromSigned: someBytes [
	"The floor someBytes sign, or TesseraTrustRefused where they are not a well-formed FLOOR (R9.3): the identities it revokes and the suites it retires each sorted by their encoding, none twice, and no more identities than the sizing part allows (§6.5.3, 'The size of a floor statement')."
	| record |
	record := TesseraTrustRecords recordOfType: 43 size: 8 elements: TesseraProfile recordElements inSigned: someBytes.
	((TesseraTrustRecords isUnsigned: (record at: 5)) and: [ TesseraTrustRecords isUnsigned: (record at: 6) ])
		ifFalse: [ ^ TesseraTrustRefused new signal: 'malformed: a floor without a sequence or an epoch' ].
	((record at: 7) isArray and: [ (record at: 7) size <= TesseraProfile revocationsBound ])
		ifFalse: [ ^ TesseraTrustRefused new signal: 'malformed: a floor with more revocations than the profile allows' ].
	(((record at: 7) allSatisfy: [ :each | TesseraTrustRecords isIdentity: each ]) and: [ TesseraTrustRecords isAscending: (record at: 7) ])
		ifFalse: [ ^ TesseraTrustRefused new signal: 'malformed: revocations that are not credential identities in their order' ].
	((record at: 8) isArray and: [ ((record at: 8) allSatisfy: [ :each | TesseraTrustRecords isUnsigned: each ]) and: [ TesseraTrustRecords isAscending: (record at: 8) ] ])
		ifFalse: [ ^ TesseraTrustRefused new signal: 'malformed: retired suites that are not suite numbers in their order' ].
	^ self basicNew
		setSigned: someBytes record: (record collect: [ :each | each isArray ifTrue: [ each asReadOnlyCopy ] ifFalse: [ each ] ]) asReadOnlyCopy;
		complete
]

{ #category : #accessing }
TesseraFloor >> epoch [
	^ self record at: 6
]

{ #category : #accessing }
TesseraFloor >> record [
	"The FLOOR that signed holds, decoded once: every credential met and every record staged is asked of it, and a statement at the profile's bound of 1,024 revocations takes 54 KB."
	^ record
]

{ #category : #testing }
TesseraFloor >> refuses: aCredential [
	"Whether aCredential does not stand at me (§6.5.3): of another deployment or lineage than mine, of which I say nothing, so that it does not stand here; of an epoch below mine; one I revoke; or of a suite I retire."
	| mine its |
	mine := self record.
	its := aCredential record.
	((its at: 3) = (mine at: 3) and: [ (its at: 4) = (mine at: 4) ]) ifFalse: [ ^ true ].
	^ self refusesIdentity: aCredential identity epoch: (its at: 5) suite: (its at: 2) under: mine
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

{ #category : #accessing }
TesseraFloor >> signed [
	^ signed
]

{ #category : #testing }
TesseraFloor >> supersedes: aFloor [
	"Whether my sequence is the higher one, by which alone floor statements are ordered (§6.5.3, 'Epoch and floor'; R9.3): a statement whose sequence is not higher than the held one's is ignored, whatever its epoch, and the order in which two arrive does not matter. Whether a machine may install me over aFloor is replacing:'s question."
	^ self sequence > aFloor sequence
]

{ #category : #verifying }
TesseraFloor >> verifiedBy: aSuite issuerKey: aPublicKey [
	aSuite recordOfSigned: signed publicKey: aPublicKey.
	^ self
]

{ #category : #testing }
TesseraFloor >> refusesRecord: aVerificationRecord [
	"Whether I refuse the credential that aVerificationRecord names (§1.2 rule 5, 'Verification records': 'A staged entry whose record names a credential that the leader's floor now refuses is dropped'; 'When the floor refuses one'): its epoch under mine, its identity one I revoke, or its suite one I retire, which the record keeps for this (TesseraVerificationRecord; TM5's slice 5e4b, TM7's slice 7b)."
	^ self
		refusesIdentity: aVerificationRecord credential
		epoch: aVerificationRecord epoch
		suite: aVerificationRecord suiteNumber
		under: self record
]

{ #category : #installing }
TesseraFloor >> replacing: aFloorOrNil [
	"The floor that a machine which holds aFloorOrNil holds once it has met me, whose signature has verified (verifiedBy:issuerKey:; §6.5.3, 'Epoch and floor'): aFloorOrNil itself where my sequence is not higher, for then I am ignored, and otherwise I, installed whole. TesseraTrustRefused, and the machine keeps what it holds, where I am of another deployment or lineage, or of a higher sequence and withdraw what the held floor refuses (withdrawalFrom:)."
	aFloorOrNil ifNil: [ ^ self ].
	(self deployment = aFloorOrNil deployment and: [ self lineage = aFloorOrNil lineage ]) ifFalse: [ ^ TesseraTrustRefused new signal: 'a floor of another deployment or lineage' ].
	(self supersedes: aFloorOrNil) ifFalse: [ ^ aFloorOrNil ].
	(self withdrawalFrom: aFloorOrNil) ifNotNil: [ :what | ^ TesseraTrustRefused new signal: 'a floor of a higher sequence that ' , what ].
	^ self
]

{ #category : #installing }
TesseraFloor >> withdrawalFrom: aFloor [
	"What I, of a higher sequence, would withdraw of aFloor, as words that end a refusal, or nil (§6.5.3: 'The floor only rises, and a revocation is never withdrawn'): an epoch lower than its; at the same epoch, a credential it revokes and I do not list; or, at any epoch, a suite it retires and I do not (a floor statement carries every retired suite forward; §6.5.6). Where my epoch is the higher one, a credential I leave out may have fallen below it, as the rises of the floor intend; an identity carries no epoch, so no machine can tell one that has not, and keeping it listed is the issuer's duty alone."
	| listed |
	self epoch < aFloor epoch ifTrue: [ ^ 'lowers the epoch' ].
	(aFloor retiredSuites allSatisfy: [ :each | self retiredSuites includes: each ]) ifFalse: [ ^ 'accepts a retired suite again' ].
	self epoch = aFloor epoch ifFalse: [ ^ nil ].
	listed := self revoked asSet.
	^ (aFloor revoked allSatisfy: [ :each | listed includes: each ])
		ifTrue: [ nil ]
		ifFalse: [ 'withdraws a revocation' ]
]

{ #category : #accessing }
TesseraFloor >> deployment [
	^ self record at: 3
]

{ #category : #accessing }
TesseraFloor >> lineage [
	^ self record at: 4
]

{ #category : #testing }
TesseraFloor >> refusesIdentity: anIdentity epoch: anEpoch suite: aSuite under: aRecord [
	"Whether a credential of anIdentity, anEpoch and aSuite is refused by aRecord, my FLOOR decoded once."
	^ anEpoch < (aRecord at: 6)
		or: [ ((aRecord at: 7) includes: anIdentity)
		or: [ (aRecord at: 8) includes: aSuite ] ]
]

{ #category : #testing }
TesseraFloor >> refusesCredentialRecord: aCredentialRecord [
	"Whether I refuse the credential of a TesseraCredentialRecord (§6.5.4, 'Ending' and 'Credential records'): its epoch under mine, its identity one I revoke, or its suite one I retire. A machine keeps records of its own lineage's credentials alone, and holds a floor of no other."
	^ self
		refusesIdentity: aCredentialRecord identity
		epoch: aCredentialRecord epoch
		suite: aCredentialRecord suiteNumber
		under: self record
]

{ #category : #accessing }
TesseraFloor >> suiteNumber [
	^ self record at: 2
]

{ #category : #initialization }
TesseraFloor >> setSigned: someBytes record: anArray [
	signed := someBytes.
	record := anArray
]
