"I hold what tests of a restoration at the identity authority's process share and no test of my own (TESSERA §6.4.3; TM9's slices 9g0 and 9g1): TesseraIssuerTestCase's loop and machines, a backup that a voter of group 1 made (digest), the trust root's word for an issuer of a further lineage, and machines provisioned for it. restorerFor:over: is an operator's side as a process has it, whose waiting steps the loop and every machine here."
Class {
	#name : #TesseraRestoringAuthorityCase,
	#superclass : #TesseraIssuerTestCase,
	#instVars : [ 'digest' ],
	#category : 'Tessera-Node-Tests'
}

{ #category : #testing }
TesseraRestoringAuthorityCase class >> isAbstract [
	^ self == TesseraRestoringAuthorityCase
]

{ #category : #helpers }
TesseraRestoringAuthorityCase >> restorerOver: aLink [
	"The operator's side over aLink, an open channel of its machine."
	^ TesseraSteppedRestorer over: aLink waiting: [ :block | self stepUntil: block ]
]

{ #category : #helpers }
TesseraRestoringAuthorityCase >> backUp [
	"node-1, a voter of group 1, makes a backup and the authority registers it."
	| signed backup copy |
	signed := (authority admit: 'node-1' utf8Encoded over: (self suite publicKeyOf: 'node-1') roles: { self voter }) at: 3.
	copy := TesseraSha384 digestOf: 'a copy' utf8Encoded.
	backup := TesseraBackupRecord suite: self suite suiteNumber profile: TesseraProfile channelProfile deployment: 'shop' utf8Encoded lineage: 1 group: 1 base: { 0. 0 } position: { 5. 1 } homes: { { 1. 1. 5. 5. copy } } entriesDigest: copy.
	digest := authority registerBackup: backup bytes statement: (self wordOf: backup under: signed) credential: signed
]

{ #category : #helpers }
TesseraRestoringAuthorityCase >> wordOf: aBackup under: signedCredential [
	^ self wordOf: aBackup under: signedCredential key: 'node-1'
]

{ #category : #helpers }
TesseraRestoringAuthorityCase >> wordOf: aBackup under: signedCredential key: aKeyName [
	"What a replica of group 1 in lineage 1 says of its backup (type 11)."
	^ self suite
		signRecord: (TesseraTrustRecords statementSuite: self suite suiteNumber deployment: 'shop' utf8Encoded lineage: 1 type: 11 signer: (TesseraCredential fromSigned: signedCredential) identity subject: { nil. nil. 1 } fence: { 7. 1 } body: aBackup digest)
		key: aKeyName
]

{ #category : #helpers }
TesseraRestoringAuthorityCase >> certificateFor: aLineage key: aKeyName by: aRootName [
	^ self suite
		signRecord: (TesseraTrustRecords issuerSuite: self suite suiteNumber deployment: 'shop' utf8Encoded lineage: aLineage publicKey: (self suite publicKeyOf: aKeyName))
		key: aRootName
]

{ #category : #helpers }
TesseraRestoringAuthorityCase >> storeOfNext: aName number: aNumber [
	"The trust store of a machine that the operator provisioned for lineage 2 under aNumber."
	| store |
	store := TesseraTrustStore on: TesseraTrustJournal inMemory suite: self suite.
	store provisionRootKey: (self suite publicKeyOf: 'root') deployment: 'shop' utf8Encoded lineage: 2 machine: aName utf8Encoded issuerMachine: TesseraTestDeployment authorityMachine number: aNumber.
	^ store
]

{ #category : #helpers }
TesseraRestoringAuthorityCase >> refusalOf: aBlock [
	^ [ aBlock value. nil ] on: TesseraAuthorityRefused do: [ :e | e return: e messageText ]
]
