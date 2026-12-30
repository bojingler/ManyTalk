"The identity authority whose machine holds the issuer's key (TesseraIssuingAuthority; TESSERA §6.5.3, §7.1; TM7's slice 7e): nothing is signed before the issuer began; its statements verify under its machine's credential and the newest floor, and the issuer's key signs none of them; a restart replays both kinds of records and certifies the machine anew where the epoch went on; no credential is issued without a record."
Class {
	#name : #TesseraIssuingAuthorityTest,
	#superclass : #TesseraTrustTestCase,
	#category : 'Tessera-Node-Tests'
}

{ #category : #fixtures }
TesseraIssuingAuthorityTest >> authorityOver: aStore [
	^ TesseraIssuingAuthority store: aStore machines: (TesseraAuthority machinesOf: 3) lease: 20000000 journal: TesseraAuthorityJournal inMemory
]

{ #category : #helpers }
TesseraIssuingAuthorityTest >> check: aSignedStatement of: anAuthority [
	"The statement as whoever is given it judges it (§6.5.5): the credential under the issuer that the root certified, then the statement under both."
	| credential floor |
	credential := (TesseraCredential fromSigned: anAuthority credentialBytes) verifiedBy: self suite issuerKey: (self suite publicKeyOf: 'issuer').
	floor := (TesseraFloor fromSigned: anAuthority floorBytes) verifiedBy: self suite issuerKey: (self suite publicKeyOf: 'issuer').
	^ (TesseraStatement fromSigned: aSignedStatement) verifiedWith: self suite signer: credential floor: floor roleKind: 2
]

{ #category : #fixtures }
TesseraIssuingAuthorityTest >> storeProvisioned [
	| store |
	store := TesseraTrustStore on: TesseraTrustJournal inMemory suite: self suite.
	store provisionRootKey: (self suite publicKeyOf: 'root') deployment: self deployment lineage: 1 machine: 'authority' utf8Encoded issuerMachine: 'authority' utf8Encoded number: 1.
	^ store
]

{ #category : #tests }
TesseraIssuingAuthorityTest >> testAGateRunsPeriodIsAMinuteAtLeast [
	"Appendix A, Credentials: a gate run scales the rotation period, to no less than 60 seconds."
	| authority |
	authority := self authorityOver: self storeProvisioned.
	self should: [ authority period: 59999999 bound: 1024 ] raise: TesseraAuthorityRefused.
	authority period: 60000000 bound: 1024
]

{ #category : #tests }
TesseraIssuingAuthorityTest >> testARestartReplaysAndRenews [
	"The issuer's epochs go on while a machine's credential stands: at the next start the authority's machine has one of the present epoch, over the key it had, and the newest floor."
	| store authority given size |
	store := self storeProvisioned.
	authority := self authorityOver: store.
	authority beginWith: (self issuerSignedBy: 'root').
	given := authority admit: 'node-1' utf8Encoded over: (self suite publicKeyOf: 'node-1') roles: { self voter }.
	authority crash.
	self should: [ authority admit: 'node-1' utf8Encoded over: (self suite publicKeyOf: 'node-1') roles: { self voter } ] raise: TesseraAuthorityUnavailable.
	size := authority journal size.
	authority restart.
	self assert: authority journal size equals: size.
	self assert: (authority admit: 'node-1' utf8Encoded over: (self suite publicKeyOf: 'node-1') roles: { self voter }) equals: given.
	authority issuer period: 1000000 bound: 1024.
	authority advanceTo: 2000000.
	self assert: authority issuer turnEpochs.
	authority advanceTo: 4000000.
	self assert: authority issuer turnEpochs.
	self assert: authority issuer floor epoch equals: 2.
	self assert: authority credential epoch equals: 1.
	authority crash; restart.
	self assert: authority credential epoch equals: 3.
	self assert: authority credential publicKey equals: (self suite publicKeyOf: 'authority').
	self assert: store trust floor epoch equals: 2.
	self check: (authority issueSessionTo: 'shop' utf8Encoded) of: authority.
	self assert: (authority issuer standingOf: 'node-1' utf8Encoded) isEmpty
]

{ #category : #tests }
TesseraIssuingAuthorityTest >> testItsStatementsAreItsMachines [
	| authority statement |
	authority := self authorityOver: self storeProvisioned.
	authority beginWith: (self issuerSignedBy: 'root').
	statement := authority issueSessionTo: 'shop' utf8Encoded.
	self assert: (self check: statement of: authority) epoch equals: 1.
	self assert: authority credential machineId equals: 'authority' utf8Encoded.
	self assert: authority keyName equals: 'authority'.
	self should: [ self suite recordOfSigned: statement publicKey: (self suite publicKeyOf: 'issuer') ] raise: TesseraTrustRefused.
	self should: [ authority issueCredentialFor: 'node-1' utf8Encoded roles: { self voter } publicKey: #[1] ] raise: TesseraAuthorityRefused.
	self should: [ authority admit: 'node-1' utf8Encoded over: #[] roles: { self voter } ] raise: TesseraAuthorityRefused
]

{ #category : #tests }
TesseraIssuingAuthorityTest >> testNothingIsSignedBeforeTheIssuerBegan [
	"The genesis and the homes need no key; a session and a floor do, and a refused session leaves none open."
	| authority |
	authority := self authorityOver: self storeProvisioned.
	authority ensureGenesisHomes: 1.
	self should: [ authority floorBytes ] raise: TesseraAuthorityRefused.
	self should: [ authority credentialBytes ] raise: TesseraAuthorityRefused.
	self should: [ authority issueSessionTo: 'shop' utf8Encoded ] raise: TesseraAuthorityRefused.
	self assert: authority openSessionCount equals: 0.
	self should: [ authority admit: 'node-1' utf8Encoded over: (self suite publicKeyOf: 'node-1') roles: { self voter } ] raise: TesseraAuthorityRefused.
	authority beginWith: (self issuerSignedBy: 'root').
	self check: (authority issueSessionTo: 'shop' utf8Encoded) of: authority
]

{ #category : #tests }
TesseraIssuingAuthorityTest >> testARestartIsNotBehindItsEpoch [
	"The authority's clock starts again at the largest reading that a record holds, the beginning of the present epoch among them: an epoch that began 40 seconds after any other record, at a period of 60, is followed by the next one a period later by the authority's clock, though it stopped in between."
	| authority |
	authority := self authorityOver: self storeProvisioned.
	authority beginWith: (self issuerSignedBy: 'root').
	authority period: 60000000 bound: 1024.
	authority advanceTo: 60000000.
	authority issuer turnEpochs.
	self assert: authority issuer epoch equals: 2.
	authority advanceTo: 100000000.
	authority issuer period: 40000000 bound: 1024.
	authority issuer turnEpochs.
	self assert: authority issuer epoch equals: 3.
	authority crash; restart.
	self assert: authority clock equals: 100000000
]

{ #category : #tests }
TesseraIssuingAuthorityTest >> testItRegistersABackupAndRestoresNothingYet [
	"§6.5.5: the word of a replica about its backup is verified under the issuer's key, the floor and its own key, and registered. A restoration needs an issuer certified for the new lineage, which nothing makes yet (TM9's slice 9g), so an authority with keys refuses one whatever it is told."
	| authority replica signed digest backup word |
	authority := self authorityOver: self storeProvisioned.
	authority ensureGenesisHomes: 1.
	authority beginWith: (self issuerSignedBy: 'root').
	replica := TesseraTrustRecords replicaOfGroup: 1.
	signed := (authority admit: 'node-1' utf8Encoded over: (self suite publicKeyOf: 'node-1') roles: { replica }) at: 3.
	digest := TesseraSha384 digestOf: 'a copy' utf8Encoded.
	backup := TesseraBackupRecord suite: 1 profile: TesseraProfile channelProfile deployment: self deployment lineage: 1 group: 1 base: { 0. 0 } position: { 5. 1 } homes: { { 1. 1. 5. 5. digest } } entriesDigest: digest.
	word := [ :key | self suite
		signRecord: (TesseraTrustRecords statementSuite: 1 deployment: self deployment lineage: 1 type: 11 signer: (TesseraCredential fromSigned: signed) identity subject: { nil. nil. 1 } fence: { 7. 1 } body: backup digest)
		key: key ].
	self should: [ authority registerBackup: backup bytes statement: (word value: 'node-2') credential: signed ] raise: TesseraTrustRefused.
	self should: [ authority registerBackup: backup bytes statement: (word value: 'node-1') credential: (self credentialOf: 'node-1' roles: { replica } epoch: 1 by: 'root') ] raise: TesseraTrustRefused.
	self assert: (authority registerBackup: backup bytes statement: (word value: 'node-1') credential: signed) equals: backup digest.
	authority restores: true; restoredBy: #('operator') bodiesGivenUpBy: #('keeper').
	self
		assert: ([ authority reserveLineageFor: 1 groups: { { 2. { 'node-4' utf8Encoded }. backup digest } } caller: 'operator' utf8Encoded key: #[1]. nil ] on: TesseraAuthorityRefused do: [ :e | e return: e messageText ])
		equals: 'an authority with keys restores nothing yet'
]
