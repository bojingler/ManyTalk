"What a machine keeps of its trust (TesseraTrustStore; TESSERA §6.5.3, §7.1; TM7's slice 7e), over a disk in memory: a machine that starts again holds the credential, the key's name and the floor it held; a stop before any record leaves what stood before it, and no floor that anyone was told of is forgotten; a damaged store and one of another root stop the start; provisioning is given once, for a deployment whose name is within its bound; a new secret changes the number and nothing else; a key pair's name is used once; a credential is taken for this machine and a key of its own alone; the authority's credentials stand until the floor passes them; two floors of one epoch end in the later one, whichever came first. One case runs with TS-1's true keys, in the scratch directory manytalk test grants."
Class {
	#name : #TesseraTrustStoreTest,
	#superclass : #TesseraTrustTestCase,
	#instVars : [ 'suite' ],
	#category : 'Tessera-Node-Tests'
}

{ #category : #helpers }
TesseraTrustStoreTest >> credentialOfEpoch: anEpoch [
	^ self credentialOf: 'node-1' roles: { self voter } epoch: anEpoch by: 'issuer'
]

{ #category : #helpers }
TesseraTrustStoreTest >> factsOf: aStore [
	"What aStore holds, encoded for a comparison."
	| trust |
	trust := aStore trust.
	^ TesseraTce encode: (trust isNil
		ifTrue: [ #() ]
		ifFalse: [ {
			aStore provisioning.
			aStore issuerMachine.
			(aStore keyNames collect: [ :each | each utf8Encoded ]) asArray.
			trust floor isNil ifTrue: [ nil ] ifFalse: [ trust floor signed ].
			trust credential isNil ifTrue: [ nil ] ifFalse: [ trust credential signed ].
			trust keyName isNil ifTrue: [ nil ] ifFalse: [ trust keyName utf8Encoded ].
			(trust authorities collect: [ :each | each signed ]) asArray } ])
]

{ #category : #helpers }
TesseraTrustStoreTest >> live: aStore [
	"A machine's first life: provisioned, a key pair, its credential under a first floor, the authority's, a higher floor, a renewal, a second key pair."
	self provision: aStore number: 1.
	aStore makeKey.
	aStore installIssuer: (self issuerSignedBy: 'root') floor: (self floor: 7 epoch: 3 revoked: #()) credential: (self credentialOfEpoch: 4).
	aStore trust takeAuthority: (self authorityOfEpoch: 4) issuer: aStore trust issuer.
	aStore trust meetFloor: (self floor: 8 epoch: 4 revoked: #()) issuer: aStore trust issuer.
	aStore installIssuer: (self issuerSignedBy: 'root') floor: (self floor: 8 epoch: 4 revoked: #()) credential: (self credentialOfEpoch: 5).
	aStore makeKey
]

{ #category : #helpers }
TesseraTrustStoreTest >> provision: aStore number: aNumber [
	aStore provisionRootKey: (self suite publicKeyOf: 'root') deployment: self deployment lineage: 1 machine: 'node-1' utf8Encoded issuerMachine: 'authority' utf8Encoded number: aNumber
]

{ #category : #helpers }
TesseraTrustStoreTest >> storeOn: aDisk [
	"The store of a machine's start over aDisk."
	^ TesseraTrustStore on: (TesseraTrustJournal onDisk: aDisk) suite: self suite
]

{ #category : #fixtures }
TesseraTrustStoreTest >> suite [
	^ suite isNil ifTrue: [ super suite ] ifFalse: [ suite ]
]

{ #category : #tests }
TesseraTrustStoreTest >> testACredentialIsThisMachinesOverAKeyOfItsOwn [
	"Refused: one over a key that the machine never made, one of another machine, one under another issuer's signature, one that the floor beside it refuses. That floor stays, since it verified."
	| store issuer floor |
	store := TesseraTrustStore on: TesseraTrustJournal inMemory suite: self suite.
	self provision: store number: 1.
	issuer := self issuerSignedBy: 'root'.
	floor := self floor: 7 epoch: 3 revoked: #().
	self should: [ store installIssuer: issuer floor: floor credential: (self credentialOfEpoch: 4) ] raise: TesseraTrustRefused.
	self assert: store trust floor sequence equals: 7.
	store makeKey.
	self should: [ store installIssuer: issuer floor: floor credential: (self credentialOf: 'node-2' roles: { self voter } epoch: 4 by: 'issuer') ] raise: TesseraTrustRefused.
	self should: [ store installIssuer: issuer floor: floor credential: (self suite signRecord: (TesseraTrustRecords machineCredentialSuite: 1 deployment: self deployment lineage: 1 epoch: 4 machine: 'node-2' utf8Encoded roles: { self voter } publicKey: (self suite publicKeyOf: 'node-1')) key: 'issuer') ] raise: TesseraTrustRefused.
	self should: [ store installIssuer: issuer floor: floor credential: (self credentialOf: 'node-1' roles: { self voter } epoch: 4 by: 'issuer-2') ] raise: TesseraTrustRefused.
	self should: [ store installIssuer: (self issuerSignedBy: 'root-2') floor: floor credential: (self credentialOfEpoch: 4) ] raise: TesseraTrustRefused.
	self should: [ store installIssuer: issuer floor: (self floor: 8 epoch: 5 revoked: #()) credential: (self credentialOfEpoch: 4) ] raise: TesseraTrustRefused.
	self assert: store trust floor sequence equals: 8.
	self assert: store trust credential isNil.
	store installIssuer: issuer floor: floor credential: (self credentialOfEpoch: 5).
	self assert: store isCertified
]

{ #category : #tests }
TesseraTrustStoreTest >> testADamagedStoreStopsTheStart [
	"One byte changed anywhere: nothing is skipped or guessed."
	| disk size |
	disk := TesseraMemoryDisk empty.
	self live: (self storeOn: disk).
	size := disk sizeOf: 'trust/log/000000000001'.
	self assert: size > 1000.
	0 to: size - 1 by: size // 40 do: [ :offset |
		disk damage: 'trust/log/000000000001' at: offset.
		self should: [ self storeOn: disk ] raise: TesseraLogFault.
		disk damage: 'trust/log/000000000001' at: offset ].
	self assert: (self storeOn: disk) isCertified
]

{ #category : #tests }
TesseraTrustStoreTest >> testAMachineStartsAgainWithWhatItHeld [
	| disk first again |
	disk := TesseraMemoryDisk empty.
	first := self storeOn: disk.
	self deny: first isProvisioned.
	self deny: first isCertified.
	self live: first.
	self assert: first isCertified.
	disk powerLoss.
	again := self storeOn: disk.
	self assert: (self factsOf: again) equals: (self factsOf: first).
	self assert: again isCertified.
	self assert: again trust keyName equals: 'node-1'.
	self assert: again trust floor sequence equals: 8.
	self assert: again trust credential epoch equals: 5.
	self assert: again keyNames asArray size equals: 2.
	again trust meetFloor: (self floor: 9 epoch: 6 revoked: #()) issuer: again trust issuer.
	self deny: again isCertified.
	self deny: (self storeOn: disk) isCertified
]

{ #category : #tests }
TesseraTrustStoreTest >> testAStopBeforeAnyRecordLosesNothingThatWasActedOn [
	"The process stops before its record 1, 2 and so on: what the next start holds is what the machine held, and a floor that those who watch were told of is on the disk."
	| var limit var stopped |
	limit := 0.
	stopped := true.
	[ stopped ] whileTrue: [ | memory journal store told again |
		memory := TesseraMemoryStore node: 0 quota: 1000000.
		journal := TesseraTrustJournalProbe on: memory incarnation: 1.
		journal limit: limit.
		store := TesseraTrustStore on: journal suite: self suite.
		told := OrderedCollection new.
		stopped := [
			self provision: store number: 1.
			store trust whenFloorRises: [ :floor | told add: floor sequence ].
			self live: store.
			false ] on: TesseraAuthorityUnavailable do: [ :e | e return: true ].
		journal detach.
		again := TesseraTrustStore on: (TesseraTrustJournal on: memory incarnation: 2) suite: self suite.
		self assert: (self factsOf: again) equals: (self factsOf: store).
		told isEmpty ifFalse: [ self assert: again trust floor sequence equals: told last ].
		limit := limit + 1 ].
	"Nine records: provisioning, a key pair, the issuer, two floors, two credentials, the authority's, a key pair."
	self assert: limit equals: 10
]

{ #category : #tests }
TesseraTrustStoreTest >> testAStoreIsJudgedAsAPeerIs [
	"Records that are whole, but of another root, another machine or another suite: a disk that someone else wrote gives a machine nothing."
	| memory records |
	memory := TesseraMemoryStore node: 0 quota: 1000000.
	self live: (TesseraTrustStore on: (TesseraTrustJournal on: memory incarnation: 1) suite: self suite).
	records := (TesseraTrustJournal on: memory incarnation: 1) records.
	{ 2 -> 2. 3 -> (self suite publicKeyOf: 'root-2'). 4 -> 'deployment-2' utf8Encoded. 5 -> 2. 6 -> 'node-2' utf8Encoded } do: [ :change | | journal altered |
		journal := TesseraTrustJournal inMemory.
		altered := records first copy.
		altered at: change key put: change value.
		journal append: altered.
		2 to: records size do: [ :index | journal append: (records at: index) ].
		self should: [ TesseraTrustStore on: journal suite: self suite ] raise: TesseraTrustRefused ]
]

{ #category : #tests }
TesseraTrustStoreTest >> testProvisioningIsGivenOnce [
	"The same again is no act; anything else is refused, but for a higher number and another machine of the issuer's under it, which keep what the machine holds."
	| journal store before |
	journal := TesseraTrustJournal inMemory.
	store := TesseraTrustStore on: journal suite: self suite.
	self live: store.
	before := journal size.
	self provision: store number: 1.
	self assert: journal size equals: before.
	self should: [ self provision: store number: 0 ] raise: TesseraTrustRefused.
	self should: [ store provisionRootKey: (self suite publicKeyOf: 'root') deployment: self deployment lineage: 1 machine: 'node-2' utf8Encoded issuerMachine: 'authority' utf8Encoded number: 2 ] raise: TesseraTrustRefused.
	self should: [ store provisionRootKey: (self suite publicKeyOf: 'root-2') deployment: self deployment lineage: 1 machine: 'node-1' utf8Encoded issuerMachine: 'authority' utf8Encoded number: 2 ] raise: TesseraTrustRefused.
	self should: [ store provisionRootKey: (self suite publicKeyOf: 'root') deployment: self deployment lineage: 1 machine: 'node-1' utf8Encoded issuerMachine: 'authority-2' utf8Encoded number: 1 ] raise: TesseraTrustRefused.
	self assert: journal size equals: before.
	self provision: store number: 2.
	self assert: store provisioning equals: 2.
	self assert: store isCertified.
	self assert: (TesseraTrustStore on: journal suite: self suite) provisioning equals: 2
]

{ #category : #tests }
TesseraTrustStoreTest >> testWithTrueKeys [
	"TS-1: the pairs are the runtime's, a name taken there is passed over, and a machine that starts again proves itself with the key its store names."
	| names |
	SystemTrust hasKeys ifFalse: [ ^ self skip: 'no directory of keys is granted (manytalk test grants a scratch one)' ].
	suite := TesseraSignedSuite new.
	names := #('root' 'issuer' 'node-1' 'node-1.2' 'node-1.3').
	names do: [ :each | suite destroyKey: each ].
	[ | disk store again proof |
	suite makeRootKey: 'root'.
	suite makeKey: 'issuer'.
	suite makeKey: 'node-1'.
	disk := TesseraMemoryDisk empty.
	store := self storeOn: disk.
	self provision: store number: 1.
	self assert: store makeKey equals: 'node-1.2'.
	self assert: store makeKey equals: 'node-1.3'.
	store
		installIssuer: (self issuerSignedBy: 'root')
		floor: (self floor: 7 epoch: 3 revoked: #())
		credential: (suite signRecord: (TesseraTrustRecords machineCredentialSuite: 1 deployment: self deployment lineage: 1 epoch: 4 machine: 'node-1' utf8Encoded roles: { self voter } publicKey: (store publicKeyOf: 'node-1.2')) key: 'issuer').
	again := self storeOn: disk.
	self assert: again isCertified.
	self assert: again trust keyName equals: 'node-1.2'.
	proof := suite sign: #[1 2 3] context: 'TESSERA-TS1:channel' key: again trust keyName.
	self assert: (suite verify: proof of: #[1 2 3] context: 'TESSERA-TS1:channel' publicKey: again trust credential publicKey) ] ensure: [ names do: [ :each | suite destroyKey: each ] ]
]

{ #category : #tests }
TesseraTrustStoreTest >> testAMachineWithoutACredentialStartsNoProcess [
	"Neither one never provisioned nor one that was not enrolled yet opens a channel (checkStanding)."
	| disk store |
	disk := TesseraMemoryDisk empty.
	self should: [ TesseraTrustStore standingOn: disk suite: self suite ] raise: TesseraTrustRefused.
	store := self storeOn: disk.
	self provision: store number: 1.
	store makeKey.
	self should: [ TesseraTrustStore standingOn: disk suite: self suite ] raise: TesseraTrustRefused
]

{ #category : #helpers }
TesseraTrustStoreTest >> authorityOfEpoch: anEpoch [
	"The credential of the identity authority's machine at anEpoch."
	^ self credentialOf: 'authority' roles: { TesseraTrustRecords identityAuthority } epoch: anEpoch by: 'issuer'
]

{ #category : #tests }
TesseraTrustStoreTest >> testTheAuthoritysCredentialsStandUntilTheFloorPassesThem [
	"§6.5.5: a statement is verified by the credential that it names, so the authority's earlier one stays beside its next until the floor refuses it, across a start of the machine too; one of another machine, of another role or below the floor is no authority's."
	| disk store issuer epochs |
	disk := TesseraMemoryDisk empty.
	store := self storeOn: disk.
	self live: store.
	issuer := store trust issuer.
	"The record kept of the first is of the one that stands there now."
	epochs := [ :its | | held |
		held := its trust authorities.
		self assert: (its trust authorityRecord ifNotNil: [ :record | record identity ]) equals: (held isEmpty ifFalse: [ held first identity ]).
		(held collect: [ :each | each epoch ]) asArray ].
	self assert: (epochs value: store) equals: #(4) asArray.
	self assert: (store trust takeAuthority: (self authorityOfEpoch: 5) issuer: issuer).
	self deny: (store trust takeAuthority: (self authorityOfEpoch: 5) issuer: issuer).
	self assert: (epochs value: store) equals: #(5 4) asArray.
	disk powerLoss.
	self assert: (epochs value: (self storeOn: disk)) equals: #(5 4) asArray.
	self should: [ store trust takeAuthority: (self credentialOfEpoch: 5) issuer: issuer ] raise: TesseraTrustRefused.
	self should: [ store trust takeAuthority: (self authorityOfEpoch: 3) issuer: issuer ] raise: TesseraTrustRefused.
	store trust meetFloor: (self floor: 9 epoch: 5 revoked: #()) issuer: issuer.
	self assert: (epochs value: store) equals: #(5) asArray.
	disk powerLoss.
	self assert: (epochs value: (self storeOn: disk)) equals: #(5) asArray.
	store trust meetFloor: (self floor: 10 epoch: 5 revoked: { store trust authorities first identity }) issuer: issuer.
	self assert: (epochs value: store) isEmpty.
	self assert: (epochs value: (self storeOn: disk)) isEmpty
]

{ #category : #tests }
TesseraTrustStoreTest >> testTwoFloorsOfOneEpochInEitherOrder [
	"§6.5.3, 'Epoch and floor': two statements at one epoch, the later with one revocation more, reach a machine in either order, and it stops after each: it holds the later one, and never accepts again what that one revokes. The second is as large as a floor may be (1,024 revocations)."
	| many earlier later |
	many := (1 to: TesseraProfile revocationsBound) collect: [ :i | | buffer |
		buffer := ByteBuffer new: 48.
		buffer at: 47 put: i // 256.
		buffer at: 48 put: i \\ 256.
		buffer asByteArray ].
	earlier := self floor: 9 epoch: 4 revoked: (many copyFrom: 1 to: TesseraProfile revocationsBound - 1).
	later := self floor: 10 epoch: 4 revoked: many.
	{ { earlier. later }. { later. earlier } } do: [ :order | | disk |
		disk := TesseraMemoryDisk empty.
		self live: (self storeOn: disk).
		order do: [ :signed | | store before |
			store := self storeOn: disk.
			before := store trust floor sequence.
			store trust meetFloor: signed issuer: store trust issuer.
			disk powerLoss.
			self assert: (self storeOn: disk) trust floor sequence equals: (before max: (TesseraFloor fromSigned: signed) sequence) ].
		self assert: (self storeOn: disk) trust floor signed equals: later ]
]

{ #category : #tests }
TesseraTrustStoreTest >> testARotationIsKeptWithItsOrder [
	"§6.5.3, 'Key rotation' 3, 6 and 7: the new pair and the order's identifier are one record, before anything asks for them; there is one pair until there is an answer, whatever other order comes; a machine that starts again holds the same; an enrollment is refused meanwhile, over either key. A credential over the new key ends it, and one over the old key with the word that no rotation is made; the order begins none again."
	| journal store before order other under var again |
	journal := TesseraTrustJournal on: (TesseraMemoryStore node: 0 quota: 1000000) incarnation: 1.
	store := TesseraTrustStore on: journal suite: self suite.
	order := ByteArray new: 16.
	other := (ByteArray new: 15) , #[1].
	self provision: store number: 1.
	self should: [ store beginRotation: order ] raise: TesseraTrustRefused.
	store makeKey.
	store installIssuer: (self issuerSignedBy: 'root') floor: (self floor: 7 epoch: 3 revoked: #()) credential: (self credentialOfEpoch: 4).
	before := journal size.
	under := store beginRotation: order.
	self assert: journal size equals: before + 1.
	self assert: under asArray = { order. 'node-1'. 'node-1.2' }.
	self assert: (store beginRotation: other) == under.
	self should: [ store enrollmentOver: [ :context | context ] ] raise: TesseraTrustRefused.
	store trust installIssuer: (self issuerSignedBy: 'root') credential: (self credentialOfEpoch: 5) key: 'node-1'.
	self assert: store isRotating.
	again := TesseraTrustStore on: journal suite: self suite.
	self assert: again rotation asArray = under asArray.
	self assert: (again publicKeyOf: 'node-1.2') = (self suite publicKeyOf: 'node-1.2').
	self deny: again hasRetiredKeys.
	again endRotation.
	self deny: again isRotating.
	self assert: again hasRetiredKeys.
	self assert: again keyToEnroll equals: 'node-1'.
	self should: [ again beginRotation: order ] raise: TesseraTrustRefused.
	self assert: ((again beginRotation: other) at: 3) equals: 'node-1.3'.
	self provision: again number: 2.
	self deny: again isRotating.
	self assert: again keyToEnroll equals: 'node-1.4'.
	again := TesseraTrustStore on: journal suite: self suite.
	self assert: { again isRotating. again isAnswered: order. again isAnswered: other } equals: #(false true true) asArray
]

{ #category : #tests }
TesseraTrustStoreTest >> testANewSecretChangesTheNumberAlone [
	"§6.5.3, 'A new secret': one record, and the machine keeps its key pair, its credential and the key rotation under way, whose request names the new number and the new secret; a stop before the record leaves it under the old number. The same again is no act; a lower number is refused, and so are the facts of another root, deployment, lineage, machine or issuer's machine, and a machine that was never provisioned. A provisioning after it gives a new key again."
	| memory journal store facts order before again |
	memory := TesseraMemoryStore node: 0 quota: 1000000.
	journal := TesseraTrustJournalProbe on: memory incarnation: 1.
	store := TesseraTrustStore on: journal suite: self suite.
	facts := { self suite publicKeyOf: 'root'. self deployment. 1. 'node-1' utf8Encoded. 'authority' utf8Encoded }.
	self should: [ store takeNumber: 2 of: facts ] raise: TesseraTrustRefused.
	self provision: store number: 1.
	store makeKey.
	store installIssuer: (self issuerSignedBy: 'root') floor: (self floor: 7 epoch: 3 revoked: #()) credential: (self credentialOfEpoch: 4).
	order := ByteArray new: 16.
	store beginRotation: order.
	before := journal size.
	{ 1 -> (self suite publicKeyOf: 'root-2'). 2 -> 'deployment-2' utf8Encoded. 3 -> 2. 4 -> 'node-2' utf8Encoded. 5 -> 'authority-2' utf8Encoded } do: [ :change | | others |
		others := facts copy.
		others at: change key put: change value.
		self should: [ store takeNumber: 2 of: others ] raise: TesseraTrustRefused ].
	store takeNumber: 1 of: facts.
	self assert: journal size equals: before.
	journal limit: before.
	self should: [ store takeNumber: 3 of: facts ] raise: TesseraAuthorityUnavailable.
	journal detach.
	again := TesseraTrustStore on: (TesseraTrustJournal on: memory incarnation: 2) suite: self suite.
	self assert: again provisioning equals: 1.
	again takeNumber: 3 of: facts; takeNumber: 3 of: facts.
	self should: [ again takeNumber: 2 of: facts ] raise: TesseraTrustRefused.
	{ again. TesseraTrustStore on: (TesseraTrustJournal on: memory incarnation: 2) suite: self suite } do: [ :each |
		self assert: (memory lastIndex) equals: before + 1.
		self assert: each provisioning equals: 3.
		self assert: each secretName equals: 'node-1.p3'.
		self assert: each isCertified.
		self assert: each trust credential signed equals: store trust credential signed.
		self assert: each rotation asArray = store rotation asArray.
		self assert: each keyNames asArray equals: store keyNames asArray.
		self assert: each keyToEnroll equals: 'node-1' ].
	self provision: again number: 4.
	self assert: again provisioning equals: 4.
	self deny: again isRotating.
	self assert: again keyToEnroll equals: 'node-1.3'
]

{ #category : #tests }
TesseraTrustStoreTest >> testADeploymentsIdentityHasABound [
	"Appendix A, 'Credentials': a deployment identity takes at most 256 bytes. No machine is provisioned for one of 257, and nothing is recorded."
	| journal store give |
	journal := TesseraTrustJournal inMemory.
	store := TesseraTrustStore on: journal suite: self suite.
	give := [ :size | store provisionRootKey: (self suite publicKeyOf: 'root') deployment: (ByteArray new: size) lineage: 1 machine: 'node-1' utf8Encoded issuerMachine: 'authority' utf8Encoded number: 1 ].
	self should: [ give value: TesseraProfile deploymentBound + 1 ] raise: TesseraTrustRefused.
	self assert: journal size equals: 0.
	give value: TesseraProfile deploymentBound.
	self assert: store trust deployment size equals: 256
]
