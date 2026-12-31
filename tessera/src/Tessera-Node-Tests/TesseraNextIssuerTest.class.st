"A restoration of a deployment with keys as its identity authority sees it (TESSERA §6.4.3, §6.5.3; TM9's slice 9g0): a further recovery lineage has an issuer of its own, without which the present one is not fenced; the fence passes the authority's machine, its statements and its door to the new lineage; and whatever a machine still holds of the old one opens nothing, renews nothing and enrolls nowhere, after a start of the authority and after the old body was given up too."
Class {
	#name : #TesseraNextIssuerTest,
	#superclass : #TesseraRestoringAuthorityCase,
	#instVars : [ 'steps', 'root' ],
	#category : 'Tessera-Node-Tests'
}

{ #category : #steps }
TesseraNextIssuerTest >> reserve [
	"The operator reserves lineage 2, its group 2 on three new machines; steps are the operator's on the authority's machine, root those on the root's."
	authority restores: true; restoredBy: #('operator') bodiesGivenUpBy: #('keeper').
	authority reserveLineageFor: 1 groups: { { 2. #('node-4' 'node-5' 'node-6') collect: [ :each | each utf8Encoded ]. digest } } caller: 'operator' utf8Encoded key: #[1].
	steps := TesseraTrustSetup disk: TesseraMemoryDisk empty suite: self suite.
	root := TesseraMemoryDisk empty
]

{ #category : #steps }
TesseraNextIssuerTest >> beginNext [
	steps makeNextIssuerBy: authority.
	authority beginNextWith: (self certificateFor: 2 key: 'issuer.l2' by: 'root')
]

{ #category : #steps }
TesseraNextIssuerTest >> fence [
	^ authority fenceLineage: 1 caller: 'operator' utf8Encoded key: #[2]
]

{ #category : #steps }
TesseraNextIssuerTest >> returnToService [
	"The three machines of group 2 have their backup and show that they run, and the baseline of lineage 2 is declared."
	| names storage |
	names := #('node-4' 'node-5' 'node-6') collect: [ :each | each utf8Encoded ].
	storage := [ :name | (self suite digest: name) copyFrom: 1 to: 16 ].
	loop letPass: 20000000.
	authority advanceTo: loop reading.
	#('node-1' 'node-2' 'node-3') do: [ :each | authority keep: each utf8Encoded of: 1 in: 1 as: 0 digest: nil caller: 'operator' utf8Encoded key: each utf8Encoded ].
	names do: [ :each | authority confirmBackupTo: each in: 2 storage: (storage value: each) ].
	names do: [ :each | authority showStorage: (storage value: each) of: each in: 2 ].
	authority declareBaselineOf: 2 accepting: #() caller: 'operator' utf8Encoded key: #[5]
]

{ #category : #tests }
TesseraNextIssuerTest >> testNoLineageIsFencedWithoutItsIssuer [
	"A fence cannot be taken back, and nobody could sign for what comes after: so it is refused until the issuer of the reserved lineage has begun, under a certificate of the trust root for that lineage and that key alone. Until then the present lineage goes on."
	| certificate |
	self backUp.
	self assert: (self refusalOf: [ authority beginNextWith: #[1] ]) equals: 'no lineage is reserved'.
	self reserve.
	self assert: ((self refusalOf: [ self fence ]) beginsWith: 'lineage 2 has no issuer that the trust root certified').
	certificate := self certificateFor: 2 key: 'issuer.l2' by: 'root'.
	self assert: ((self refusalOf: [ authority beginNextWith: certificate ]) beginsWith: 'no issuer was made here for lineage 2').
	steps makeNextIssuerBy: authority.
	self should: [ authority beginNextWith: authority issuer signedIssuer ] raise: TesseraTrustRefused.
	self should: [ authority beginNextWith: (self certificateFor: 3 key: 'issuer.l2' by: 'root') ] raise: TesseraTrustRefused.
	self should: [ authority beginNextWith: (self certificateFor: 2 key: 'issuer.l2' by: 'root-2') ] raise: TesseraTrustRefused.
	self assert: ((self refusalOf: [ authority beginNextWith: (self certificateFor: 2 key: 'issuer' by: 'root') ]) beginsWith: 'the certificate is over another key').
	self assert: ((self refusalOf: [ self fence ]) beginsWith: 'lineage 2 has no issuer that the trust root certified').
	self assert: { authority lineage. authority credential lineage } equals: { 1. 1 }.
	authority beginNextWith: certificate; beginNextWith: certificate.
	self assert: { authority lineage. authority credential lineage. authority issuer signedIssuer = certificate } equals: { 1. 1. false }.
	authority admit: 'node-2' utf8Encoded over: (self suite publicKeyOf: 'node-2') roles: { self voter }.
	self assert: (TesseraCredential fromSigned: ((authority issuer standingOf: 'node-2' utf8Encoded) first at: 4)) lineage equals: 1.
	self fence.
	self assert: { authority lineage. authority credential lineage. authority issuer signedIssuer = certificate } equals: { 2. 2. true }.
	self assert: (authority issuer enrollmentOf: 'node-2' utf8Encoded) isNil
]

{ #category : #tests }
TesseraNextIssuerTest >> testAReservationThatIsReplacedNeedsItsOwnIssuer [
	"The issuer of lineage 2 has begun, and another reservation takes its place: that is lineage 3, for which the root has certified nobody."
	self backUp; reserve; beginNext.
	authority reserveLineageFor: 1 groups: { { 2. { 'node-7' utf8Encoded }. digest } } caller: 'operator' utf8Encoded key: #[3].
	self assert: ((self refusalOf: [ self fence ]) beginsWith: 'lineage 3 has no issuer that the trust root certified').
	steps makeNextIssuerBy: authority.
	authority beginNextWith: (self certificateFor: 3 key: 'issuer.l3' by: 'root').
	self fence.
	self assert: { authority lineage. authority credential lineage } equals: { 3. 3 }
]

{ #category : #tests }
TesseraNextIssuerTest >> testTheFencePassesTheAuthorityToTheNextIssuer [
	"What I sign from the fence on verifies under lineage 2's issuer, floor and credential, and under nothing of lineage 1. What was signed there can still be judged: a backup made before the fence is registered after it, under the last floor of its lineage. A start of the authority finds the same."
	| old oldFloor check again signed backup copy size |
	self backUp; reserve; beginNext.
	old := authority credential.
	oldFloor := authority floorBytes.
	check := [ :statement | | issuer credential |
		issuer := (TesseraIssuer fromSigned: authority issuer signedIssuer) verifiedBy: self suite rootKey: (self suite publicKeyOf: 'root').
		self assert: issuer lineage equals: 2.
		credential := (TesseraCredential fromSigned: authority credentialBytes) verifiedBy: self suite issuerKey: issuer publicKey.
		(TesseraStatement fromSigned: statement) verifiedWith: self suite signer: credential floor: ((TesseraFloor fromSigned: authority floorBytes) verifiedBy: self suite issuerKey: issuer publicKey) roleKind: 2 ].
	check value: self fence.
	self assert: (TesseraStatement fromSigned: authority fenceStatement) statementType equals: 4.
	check value: (authority issueSessionTo: 'shop' utf8Encoded).
	self deny: authority credential signed = old signed.
	self should: [ authority trust judge: old signed issuer: authority trust issuer ] raise: TesseraTrustRefused.
	self assert: (authority floorBytesOf: 1) equals: oldFloor.
	self assert: (self refusalOf: [ authority floorBytesOf: 3 ]) notNil.
	signed := self suite
		signRecord: (TesseraTrustRecords machineCredentialSuite: self suite suiteNumber deployment: 'shop' utf8Encoded lineage: 1 epoch: 1 machine: 'node-1' utf8Encoded roles: { self voter } publicKey: (self suite publicKeyOf: 'node-1'))
		key: 'issuer'.
	copy := TesseraSha384 digestOf: 'another copy' utf8Encoded.
	backup := TesseraBackupRecord suite: self suite suiteNumber profile: TesseraProfile channelProfile deployment: 'shop' utf8Encoded lineage: 1 group: 1 base: { 0. 0 } position: { 6. 1 } homes: { { 1. 1. 6. 6. copy } } entriesDigest: copy.
	self assert: (authority registerBackup: backup bytes statement: (self wordOf: backup under: signed) credential: signed) equals: backup digest.
	again := { authority credentialBytes. authority floorBytes. authority fenceStatement }.
	size := authority journal size.
	authority crash; restart.
	self assert: { authority credentialBytes. authority floorBytes. authority fenceStatement } equals: again.
	self assert: { authority lineage. authority journal size } equals: { 2. size }.
	self assert: (authority floorBytesOf: 1) equals: oldFloor
]

{ #category : #tests }
TesseraNextIssuerTest >> testTheNextIssuerKeepsTheRunsMeasures [
	"A gate run scales the rotation period and the bound, and a restoration in it does not bring the profile's back."
	self backUp; reserve; beginNext.
	authority period: 60000000 bound: 4.
	self fence.
	self assert: { authority issuer period. authority issuer bound } equals: { 60000000. 4 }
]

{ #category : #tests }
TesseraNextIssuerTest >> testTheDoorPassesToTheNextLineage [
	"§6.4.3, step 2; the gate's 'The fence outlives the body' at the authority. A caller and a voter of lineage 1 hold open channels; what they ask in the pass that finds the fence, a session, a renewal, a lease, is not answered. After it their credentials open no channel, and their enrollment secrets, though of the very number that the machine has in lineage 2, enroll nobody; after a start of the authority and after the body of lineage 1 was given up it is the same. Machines provisioned for lineage 2 are served."
	| caller voter var links before got next refused |
	self backUp.
	self expect: 'shop' roles: { TesseraTrustRecords caller: 'shop' utf8Encoded }.
	self expect: 'node-2'.
	caller := self storeOf: 'shop' number: 1.
	voter := self storeOf: 'node-2' number: 1.
	self ask: caller; ask: voter.
	links := { self channelOf: caller. self channelOf: caller. self channelOf: voter }.
	self reserve; beginNext.
	links first write: (TesseraAuthorityWire sessionRequest: 'shop' utf8Encoded).
	(links at: 2) write: TesseraAuthorityWire renewalRequest.
	(links at: 3) write: (TesseraAuthorityWire leaseRequest: { 'node-2' utf8Encoded. 1. ByteArray new: 16 }).
	before := authority openSessionCount.
	self fence.
	got := OrderedCollection new.
	self stepUntil: [
		all do: [ :each | each read: links do: [ :link :payload | got add: payload ] ].
		links allSatisfy: [ :each | each isClosed ] ].
	self assert: got isEmpty.
	self assert: { before. authority openSessionCount. loop status first = port } equals: { 0. 0. true }.
	self assert: (lines anySatisfy: [ :line | line includesSubstring: 'serves lineage 2 now' ]).
	self expect: 'shop' roles: { TesseraTrustRecords caller: 'shop' utf8Encoded }.
	refused := [ | link fresh |
		link := (self connectionsOf: caller) connectTo: TesseraTestDeployment authorityMachine port: port role: caller trust credential roles first peerRole: TesseraTrustRecords identityAuthority millis: 2000.
		self stepUntil: [ link isOpen or: [ link isClosed ] ].
		self deny: link isOpen.
		fresh := self storeOf: 'shop' number: 1.
		self ask: fresh.
		self deny: fresh isCertified ].
	refused value.
	next := self storeOfNext: 'shop' number: 1.
	self ask: next.
	self assert: { next isCertified. next trust credential lineage } equals: { true. 2 }.
	links := { self channelOf: next }.
	links first write: (TesseraAuthorityWire sessionRequest: 'shop' utf8Encoded).
	self stepUntil: [ authority openSessionCount = 1 ].
	self returnToService.
	authority giveUpBodyOf: 1 caller: 'keeper' utf8Encoded key: #[4].
	refused value.
	loop crash; restart.
	refused value.
	self assert: { authority lineage. (authority lineages at: 1) fence. (authority lineages at: 1) hasBody } equals: { 2. 1000. false }.
	(self channelOf: next) isOpen
]

{ #category : #tests }
TesseraNextIssuerTest >> testThePortIsTakenWhileTheDoorPasses [
	"Between closing its door in lineage 1 and opening it in lineage 2 the authority loses its port to somebody else. Its process goes on and says so once, tries again each second, and says when it listens again."
	| other said |
	self backUp; reserve; beginNext; fence.
	loop connections close.
	other := TesseraConnections listenerAt: port.
	loop pass.
	said := lines select: [ :line | line includesSubstring: 'nobody reaches this machine' ].
	self assert: said size equals: 1.
	loop letPass: 1000000; pass; letPass: 1000000; pass.
	self assert: (lines select: [ :line | line includesSubstring: 'nobody reaches this machine' ]) size equals: 1.
	other close.
	loop letPass: 1000000; pass.
	self assert: lines last equals: 'this machine listens again'.
	self expect: 'visitor'.
	self assert: (self ask: (self storeOfNext: 'visitor' number: 1)) isDone
]

{ #category : #tests }
TesseraNextIssuerTest >> testABackupOutlivesTheCredentialThatSignedIt [
	"§7.6 L2701: the floor passes node-1's credential after its backup was registered. No machine takes a word of node-1 under it any more, and the authority registers nothing under it; what it registered before still restores, on its own word."
	| signed old word record backup |
	self backUp.
	signed := (authority issuer standingOf: 'node-1' utf8Encoded) first at: 4.
	record := authority lineages backupOf: digest.
	authority issuer period: 1000000 bound: 1024.
	1 to: 4 do: [ :i |
		loop letPass: 1100000.
		authority advanceTo: loop reading.
		authority issuer turnEpochs ].
	old := TesseraCredential fromSigned: signed.
	self assert: old epoch < authority issuer floor epoch.
	backup := TesseraBackupRecord suite: self suite suiteNumber profile: TesseraProfile channelProfile deployment: 'shop' utf8Encoded lineage: 1 group: 1 base: { 0. 0 } position: { 6. 1 } homes: { { 1. 1. 6. 6. digest } } entriesDigest: digest.
	word := self wordOf: backup under: signed.
	self should: [ authority registerBackup: backup bytes statement: word credential: signed ] raise: TesseraTrustRefused.
	self assert: (authority lineages backupOf: digest) equals: record.
	self reserve; beginNext; fence; returnToService.
	self assert: { authority lineage. (authority standingOfLineages at: 1) } equals: { 2. 2 }
]
