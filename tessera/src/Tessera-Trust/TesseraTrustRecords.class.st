"I build the records of TESSERA edition 17, R9.3 to R9.6, as the structures TesseraTce encodes, class side only and pure: ISSUER (41), MCRED (42) with its roles sorted by their encoding, FLOOR (43) with its revocations and retired suites sorted, each once, and no more revocations than the profile allows, STMT (44) with its subject [timelineId, homeId, group] and fence [kind, value]; a secure channel's context CHCTX (45) and proof CHPROOF (46); an enrollment's request ENROLL (47), the info of an enrollment secret ESEC (48), and a key rotation's request ROTATE (49). The roles of R9.3: 1 replica of a group, 2 identity authority, 3 directory, 4 journal, 5 recipient, 6 code publisher, 7 caller; role 8, the enrollee, is never a credential's and stands only in the context of an enrollment connection, so a credential that lists it is refused as malformed. The signed object [tbs, signature] of R9.2, the context string each kind of record is signed under, the exporter's label and length (R9.4), the salt of an enrollment secret (R9.5), and the four bytes of length before an opening, an enrollment or a rotation message, with the opening bound (R9.4). The checks of a record that arrived — isRole:, isIdentity:, isUnsigned:, isAscending:, isPublicKey: — serve the readers: TesseraCredential, TesseraFloor, TesseraStatement, TesseraChannelContext, TesseraChannelProof, TesseraEnrollment and TesseraRotation."
Class {
	#name : #TesseraTrustRecords,
	#superclass : #ValueObject,
	#kind : #abstract,
	#category : 'Tessera-Trust'
}

{ #category : #roles }
TesseraTrustRecords class >> caller: aCallerIdentity [
	^ { 7. aCallerIdentity }
]

{ #category : #roles }
TesseraTrustRecords class >> codePublisher [
	^ { 6. nil }
]

{ #category : #'signed objects' }
TesseraTrustRecords class >> contextOfType: aRecordType [
	"The context string a record of this type is signed under (R9.2; of an enrollment request R9.5, of a rotation request R9.6)."
	aRecordType = 41 ifTrue: [ ^ 'TESSERA-TS1:issuer' ].
	aRecordType = 42 ifTrue: [ ^ 'TESSERA-TS1:machine' ].
	aRecordType = 43 ifTrue: [ ^ 'TESSERA-TS1:floor' ].
	aRecordType = 44 ifTrue: [ ^ 'TESSERA-TS1:statement' ].
	aRecordType = 46 ifTrue: [ ^ 'TESSERA-TS1:channel' ].
	aRecordType = 47 ifTrue: [ ^ 'TESSERA-TS1:enroll' ].
	aRecordType = 49 ifTrue: [ ^ 'TESSERA-TS1:rotate' ].
	^ TesseraTrustRefused new signal: 'no signed records of type ' , aRecordType printString
]

{ #category : #roles }
TesseraTrustRecords class >> directory [
	^ { 3. nil }
]

{ #category : #records }
TesseraTrustRecords class >> floorSuite: aSuite deployment: aDeployment lineage: aLineage sequence: aSequence epoch: anEpoch revoked: someIdentities retiredSuites: someSuites [
	"FLOOR (R9.3): [43, suite, deployment, lineage, sequence, floorEpoch, revoked, retiredSuites]. The identities and the suites stand sorted, each once. No floor lists more than the profile's number of revocations: the issuer raises the floor instead of signing it (§6.5.3, 'The size of a floor statement'), so I refuse to build one."
	| revoked |
	revoked := self eachOnceSorted: someIdentities.
	revoked size > TesseraProfile revocationsBound ifTrue: [ ^ TesseraTrustRefused new signal: 'a floor with more revocations than the profile allows' ].
	^ { 43. aSuite. aDeployment. aLineage. aSequence. anEpoch. revoked. self eachOnceSorted: someSuites }
]

{ #category : #roles }
TesseraTrustRecords class >> identityAuthority [
	^ { 2. nil }
]

{ #category : #records }
TesseraTrustRecords class >> issuerSuite: aSuite deployment: aDeployment lineage: aLineage publicKey: aPublicKey [
	"ISSUER (R9.3): [41, suite, deployment, lineage, publicKey]."
	^ { 41. aSuite. aDeployment. aLineage. aPublicKey }
]

{ #category : #roles }
TesseraTrustRecords class >> journal [
	^ { 4. nil }
]

{ #category : #records }
TesseraTrustRecords class >> machineCredentialSuite: aSuite deployment: aDeployment lineage: aLineage epoch: anEpoch machine: aMachineId roles: someRoles publicKey: aPublicKey [
	"MCRED (R9.3): [42, suite, deployment, lineage, credentialEpoch, machineId, roles, publicKey]."
	(someRoles anySatisfy: [ :role | role first = 8 ]) ifTrue: [ ^ TesseraTrustRefused new signal: 'malformed: a credential with role 8, the enrollee' ].
	^ { 42. aSuite. aDeployment. aLineage. anEpoch. aMachineId. self sortedByEncoding: someRoles. aPublicKey }
]

{ #category : #'signed objects' }
TesseraTrustRecords class >> partsOfSigned: someBytes [
	"The tbs and the signature of a signed object, both byte strings, or TesseraTrustRefused."
	| parts |
	parts := self structureOf: someBytes elements: TesseraProfile openingElements.
	(parts isArray and: [ parts size = 2 and: [ (parts allSatisfy: [ :each | each class == ByteArray ]) ] ])
		ifFalse: [ ^ TesseraTrustRefused new signal: 'malformed: not a signed object [tbs, signature]' ].
	^ parts
]

{ #category : #roles }
TesseraTrustRecords class >> recipient [
	^ { 5. nil }
]

{ #category : #roles }
TesseraTrustRecords class >> replicaOfGroup: aGroup [
	^ { 1. aGroup }
]

{ #category : #'signed objects' }
TesseraTrustRecords class >> signed: aTbs signature: aSignature [
	"A signed object (R9.2): the TCE array [tbs, signature] of two byte strings."
	^ TesseraTce encode: { aTbs. aSignature }
]

{ #category : #sorting }
TesseraTrustRecords class >> sortedByEncoding: someStructures [
	"In ascending order of their canonical bytes, as R9.3 sorts roles, revocations and suites."
	^ (someStructures asArray sorted: [ :x :y | (TesseraRecords isBytes: (TesseraTce encode: y) before: (TesseraTce encode: x)) not ]) asArray
]

{ #category : #records }
TesseraTrustRecords class >> statementSuite: aSuite deployment: aDeployment lineage: aLineage type: aType signer: aCredentialIdentity subject: aSubject fence: aFence body: aBody [
	"STMT (R9.3): [44, suite, deployment, lineage, type, signer, subject, fence, body]."
	^ { 44. aSuite. aDeployment. aLineage. aType. aCredentialIdentity. aSubject. aFence. aBody }
]

{ #category : #roles }
TesseraTrustRecords class >> enrollee [
	"Role 8, the enrollee: no credential's, only the initiator's in the context of an enrollment connection (R9.3, R9.5)."
	^ { 8. nil }
]

{ #category : #records }
TesseraTrustRecords class >> channelContextSuite: aSuite profile: aProfileVersion deployment: aDeployment lineage: aLineage initiator: anInitiator responder: aResponder [
	"CHCTX (R9.4): [45, suite, profile, deployment, lineage, [initiatorId, [role, scope]], [responderId, [role, scope]]]; aProfileVersion is a String, the profile version in force, which stands as ASCII bytes, and each side { machine ID. role }."
	^ { 45. aSuite. aProfileVersion utf8Encoded. aDeployment. aLineage. anInitiator. aResponder }
]

{ #category : #records }
TesseraTrustRecords class >> channelProofSide: aSide binding: aBinding own: anIdentity peer: anIdentityOrNil [
	"CHPROOF (R9.4): [46, side, binding, ownCredential, peerCredential]; aSide 0 is the initiator and 1 the responder, aBinding the exporter's 48 bytes, and the peer's credential nil in the initiator's proof, made before it has seen one, and in the responder's to an enrollee, which presents none (R9.5)."
	^ { 46. aSide. aBinding. anIdentity. anIdentityOrNil }
]

{ #category : #records }
TesseraTrustRecords class >> enrollmentSuite: aSuite deployment: aDeployment lineage: aLineage machine: aMachineId provisioning: aNumber publicKey: aPublicKey binding: aBinding [
	"ENROLL (R9.5): [47, suite, deployment, lineage, machineId, provisioning, publicKey, binding]."
	^ { 47. aSuite. aDeployment. aLineage. aMachineId. aNumber. aPublicKey. aBinding }
]

{ #category : #records }
TesseraTrustRecords class >> enrollmentSecretSuite: aSuite deployment: aDeployment lineage: aLineage machine: aMachineId provisioning: aNumber [
	"ESEC (R9.5): [48, suite, deployment, lineage, machineId, provisioning], whose encoding is the info from which HKDF-Expand derives the machine's enrollment secret."
	^ { 48. aSuite. aDeployment. aLineage. aMachineId. aNumber }
]

{ #category : #records }
TesseraTrustRecords class >> rotationSuite: aSuite deployment: aDeployment lineage: aLineage machine: aMachineId provisioning: aNumber oldKey: anOldKey newKey: aNewKey order: anOrder binding: aBinding [
	"ROTATE (R9.6): [49, suite, deployment, lineage, machineId, provisioning, oldPublicKey, newPublicKey, order, binding]; anOrder is the rotation order's identifier of 16 bytes."
	^ { 49. aSuite. aDeployment. aLineage. aMachineId. aNumber. anOldKey. aNewKey. anOrder. aBinding }
]

{ #category : #sorting }
TesseraTrustRecords class >> eachOnceSorted: someStructures [
	"someStructures in ascending order of their canonical bytes, each once."
	| found |
	found := OrderedCollection new.
	(self sortedByEncoding: someStructures) do: [ :each | (found notEmpty and: [ found last = each ]) ifFalse: [ found add: each ] ].
	^ found asArray
]

{ #category : #'channel constants' }
TesseraTrustRecords class >> exporterLabel [
	"The label of the TLS exporter whose value is a connection's binding (R9.4); its context is H of the CHCTX (TesseraChannelContext exporterContext)."
	^ 'EXPORTER-TESSERA-TS1-channel'
]

{ #category : #'channel constants' }
TesseraTrustRecords class >> exporterLength [
	"A binding's bytes (R9.4)."
	^ 48
]

{ #category : #'channel constants' }
TesseraTrustRecords class >> enrollmentSecretSalt [
	"The salt of HKDF-Extract over the issuer's enrollment master secret (R9.5): 25 ASCII bytes."
	^ 'TESSERA-TS1:enroll-secret'
]

{ #category : #'opening messages' }
TesseraTrustRecords class >> openingPrefixOf: aLength [
	"The four bytes, big-endian, that precede an opening message, or an enrollment's or a rotation's request or answer, of aLength bytes (R9.4, 'Opening message'; R9.5, R9.6). A side sends none longer than the profile's opening bound: TesseraTrustRefused."
	| buffer |
	aLength > TesseraProfile openingBound ifTrue: [ ^ TesseraTrustRefused new signal: 'an opening message over the opening bound' ].
	buffer := ByteBuffer new: 4.
	1 to: 4 do: [ :i | buffer at: i put: ((aLength bitShift: (i - 4) * 8) bitAnd: 255) ].
	^ buffer asByteArray
]

{ #category : #'opening messages' }
TesseraTrustRecords class >> openingLengthOf: someBytes [
	"The length that the four bytes before an opening message state (R9.4, 'Opening bound'), or TesseraTrustRefused above the profile's opening bound, on which the side closes the connection and reads nothing further from it. A length at the bound is read."
	| length |
	someBytes size = 4 ifFalse: [ ^ TesseraTrustRefused new signal: 'malformed: an opening length is four bytes' ].
	length := someBytes inject: 0 into: [ :sum :each | (sum bitShift: 8) + each ].
	length > TesseraProfile openingBound ifTrue: [ ^ TesseraTrustRefused new signal: 'an opening message over the opening bound' ].
	^ length
]

{ #category : #checking }
TesseraTrustRecords class >> isUnsigned: aValue [
	"Whether aValue is an unsigned integer of R2, below 2^64."
	^ aValue isInteger and: [ aValue >= 0 and: [ aValue < (1 bitShift: 64) ] ]
]

{ #category : #checking }
TesseraTrustRecords class >> isIdentity: aValue [
	"Whether aValue can be a credential's identity, H of its tbs, or a binding: 48 bytes (R9.3, R9.4)."
	^ aValue class == ByteArray and: [ aValue size = 48 ]
]

{ #category : #checking }
TesseraTrustRecords class >> isPublicKey: aValue [
	"Whether aValue can be a public key: a byte string that is not empty. Its length is the suite's to check, at a verification."
	^ aValue class == ByteArray and: [ aValue notEmpty ]
]

{ #category : #checking }
TesseraTrustRecords class >> isRole: aValue [
	"Whether aValue is a role [role, scope] of R9.3: 1 with a group, 7 with a caller's identity, 2 to 6 and 8 with null."
	| kind scope |
	(aValue isArray and: [ aValue size = 2 ]) ifFalse: [ ^ false ].
	kind := aValue at: 1.
	scope := aValue at: 2.
	(kind isInteger and: [ kind between: 1 and: 8 ]) ifFalse: [ ^ false ].
	kind = 1 ifTrue: [ ^ self isUnsigned: scope ].
	kind = 7 ifTrue: [ ^ scope class == ByteArray ].
	^ scope isNil
]

{ #category : #checking }
TesseraTrustRecords class >> isAscending: someStructures [
	"Whether someStructures stand in ascending order of their canonical bytes, none twice, as R9.3 sorts revocations and suites."
	| var previous |
	previous := nil.
	someStructures do: [ :each | | bytes |
		bytes := TesseraTce encode: each.
		(previous notNil and: [ (TesseraRecords isBytes: previous before: bytes) not ]) ifTrue: [ ^ false ].
		previous := bytes ].
	^ true
]

{ #category : #'signed objects' }
TesseraTrustRecords class >> recordOfType: aCode size: aCount inSigned: someBytes [
	"recordOfType:size:elements:inSigned: for a record of a few elements (TesseraProfile openingElements)."
	^ self recordOfType: aCode size: aCount elements: TesseraProfile openingElements inSigned: someBytes
]

{ #category : #'signed objects' }
TesseraTrustRecords class >> structureOf: someBytes elements: aBound [
	"What someBytes encode, or nil where they are no canonical encoding, or one of more than aBound elements: for bytes whose sender has proved nothing yet."
	^ [ TesseraTce decode: someBytes elements: aBound ] on: TesseraEncodingError do: [ :e | e return: nil ]
]

{ #category : #'signed objects' }
TesseraTrustRecords class >> recordOfType: aCode size: aCount elements: aBound inSigned: someBytes [
	"The record of type aCode and of aCount elements that the signed object someBytes carries, its signature not looked at, or TesseraTrustRefused where they carry none: bytes a peer sent are refused, and never an error of the decoder (TM7's slice 7d)."
	| record |
	record := self structureOf: (self partsOfSigned: someBytes) first elements: aBound.
	(record isArray and: [ record size = aCount and: [ record first = aCode ] ])
		ifFalse: [ ^ TesseraTrustRefused new signal: 'malformed: no signed record of type ' , aCode printString ].
	^ record
]
