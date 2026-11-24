"I build the records of TESSERA edition 16, R9.3, as the structures TesseraTce encodes, class side only and pure: ISSUER (41), MCRED (42) with its roles sorted by their encoding, FLOOR (43) with its revocations and retired suites sorted, STMT (44) with its subject [timelineId, homeId, group] and fence [kind, value]; the roles of R9.3 (1 replica of a group, 2 identity authority, 3 directory, 4 journal, 5 recipient, 6 code publisher, 7 caller; role 8, the enrollee, is never a credential's); the signed object [tbs, signature] of R9.2 and the context string each kind of record is signed under. A credential that lists role 8 is refused as malformed."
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
	"The context string a record of this type is signed under (R9.2)."
	aRecordType = 41 ifTrue: [ ^ 'TESSERA-TS1:issuer' ].
	aRecordType = 42 ifTrue: [ ^ 'TESSERA-TS1:machine' ].
	aRecordType = 43 ifTrue: [ ^ 'TESSERA-TS1:floor' ].
	aRecordType = 44 ifTrue: [ ^ 'TESSERA-TS1:statement' ].
	aRecordType = 46 ifTrue: [ ^ 'TESSERA-TS1:channel' ].
	^ TesseraTrustRefused new signal: 'no signed records of type ' , aRecordType printString
]

{ #category : #roles }
TesseraTrustRecords class >> directory [
	^ { 3. nil }
]

{ #category : #records }
TesseraTrustRecords class >> floorSuite: aSuite deployment: aDeployment lineage: aLineage sequence: aSequence epoch: anEpoch revoked: someIdentities retiredSuites: someSuites [
	"FLOOR (R9.3): [43, suite, deployment, lineage, sequence, floorEpoch, revoked, retiredSuites]."
	^ { 43. aSuite. aDeployment. aLineage. aSequence. anEpoch. self sortedByEncoding: someIdentities. self sortedByEncoding: someSuites }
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
	parts := [ TesseraTce decode: someBytes ] on: TesseraEncodingError do: [ :e | e return: nil ].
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
