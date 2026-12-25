"The enrollment master secret is lost, and every machine is given a new secret (TESSERA §6.5.3, 'A new secret'; §7.10, 'A lost master secret'; TM7's slice 7o), by the operator's steps (TesseraTrustSetup replaceLostMasterSecret, takeIn:) and with the machines' processes over loopback connections, stepped in turn as in TesseraForcedRiseTest, whose peer I use. The issuer's own judgments are TesseraIssuerRecordsTest's, the act's refusals and its stops TesseraTrustSetupTest's.

Each process has its own disk, its own directory of keys (rings) and of secrets (secrets; TesseraDirectoriesSuite): the operator carries a machine's file and its secret by carry:, and the authority's process stops for its steps (atTheAuthority:), on whose next port the machines find it."
Class {
	#name : #TesseraNewSecretTest,
	#superclass : #TesseraForcedRiseTest,
	#instVars : [ 'disks', 'secrets' ],
	#category : 'Tessera-Node-Tests'
}

{ #category : #accessing }
TesseraNewSecretTest class >> testSelectors [
	"My own cases alone, not those of my superclass."
	^ #(#testALostMasterSecret #testASecondPartyWithANewSecret)
]

{ #category : #helpers }
TesseraNewSecretTest >> atTheAuthority: aBlock [
	"The authority's process stops, the operator does there what aBlock does with its steps, and it starts again; what aBlock answers."
	| answer |
	loop stop.
	answer := aBlock value: (self stepsAt: 'authority').
	self startAuthority.
	^ answer
]

{ #category : #helpers }
TesseraNewSecretTest >> back: aKeeper [
	aKeeper instVarNamed: 'port' put: port.
	super back: aKeeper
]

{ #category : #helpers }
TesseraNewSecretTest >> carry: aName number: aNumber [
	"What the operator brings to the machine: its file, and the secret, which stays at the authority no longer."
	| secret |
	secret := TesseraTrustSuite secretNameOfMachine: aName utf8Encoded provisioning: aNumber.
	(self diskOf: aName) replace: aName , '.prov' bytes: ((self diskOf: 'authority') bytesOf: aName , '.prov').
	(self secretsOf: aName) at: secret put: ((self secretsOf: 'authority') at: secret).
	(self stepsAt: 'authority') forget: secret
]

{ #category : #helpers }
TesseraNewSecretTest >> copyOf: aKeeper named: aName [
	| ring |
	ring := (rings at: aName) copy.
	ring addAll: #('theirs' 'theirs-2').
	^ TesseraMachineTrust suite: (TesseraDirectoriesSuite keys: ring secrets: (self secretsOf: aName) copy) facts: aKeeper trust facts
]

{ #category : #fixtures }
TesseraNewSecretTest >> diskOf: aName [
	^ disks at: aName ifAbsentPut: [ TesseraMemoryDisk empty ]
]

{ #category : #helpers }
TesseraNewSecretTest >> expect: aName roles: someRoles [
	(self stepsAt: 'authority') expect: aName roles: someRoles by: authority.
	^ (authority issuer enrollmentOf: aName utf8Encoded) provisioning
]

{ #category : #helpers }
TesseraNewSecretTest >> giveSecretTo: aKeeper of: aName [
	"The operator's one act at a machine: its process stops, takes the file in, and starts again; the new keeper."
	| next said |
	(keepers includes: aKeeper) ifTrue: [ self away: aKeeper ].
	aKeeper connections close.
	self carry: aName number: 2.
	said := (self stepsAt: aName) takeIn: aName , '.prov'.
	self assert: (said endsWith: '; the secret ' , aName , '.p2 is here; its key pair stays').
	next := self keeperOf: (self openStoreOf: aName).
	next staying: true.
	keepers add: next.
	^ next
]

{ #category : #helpers }
TesseraNewSecretTest >> keysOf: someNames [
	"The certified key and the mark of each machine's record."
	^ someNames collect: [ :each | | record |
		record := authority issuer enrollmentOf: each utf8Encoded.
		TesseraTce encode: { record certifiedKey. record isContested } ]
]

{ #category : #helpers }
TesseraNewSecretTest >> openStoreOf: aName [
	^ TesseraTrustStore on: (TesseraTrustJournal onDisk: (self diskOf: aName)) suite: (self suiteOf: aName)
]

{ #category : #fixtures }
TesseraNewSecretTest >> secretsOf: aName [
	^ secrets at: aName ifAbsentPut: [ Dictionary new ]
]

{ #category : #running }
TesseraNewSecretTest >> setUp [
	"The operator's steps for the authority's machine, in place of my superclass's authority."
	| steps |
	super setUp.
	loop stop.
	disks := Dictionary new.
	secrets := Dictionary new.
	steps := self stepsAt: 'authority'.
	(self stepsAt: 'root') makeRoot.
	(self diskOf: 'authority') replace: 'root.pub' bytes: ((self diskOf: 'root') bytesOf: 'root.pub').
	steps makeIssuerFor: 'shop' machine: 'authority' root: 'root.pub'.
	(self diskOf: 'root') replace: 'issuer.req' bytes: ((self diskOf: 'authority') bytesOf: 'issuer.req').
	(self stepsAt: 'root') certifyIssuer: 'issuer.req'.
	(self diskOf: 'authority') replace: 'issuer.cert' bytes: ((self diskOf: 'root') bytesOf: 'issuer.cert').
	steps beginIssuer: 'issuer.cert' voters: 3 leaseMillis: 4000 homes: 1.
	steps makeEnrollmentSecret.
	self startAuthority
]

{ #category : #helpers }
TesseraNewSecretTest >> startAuthority [
	"The authority's process on its disk, which lets machines enroll where the master secret is there (TesseraAuthorityMain runAuthority:)."
	authority := TesseraAuthorityMain issuingAuthorityOn: (self diskOf: 'authority') suite: (self suiteOf: 'authority').
	authority checkStanding.
	authority obeying: #('ops').
	self serve: [ :each |
		(authority trust suite holdsSecret: TesseraTrustSuite masterSecretName) ifTrue: [
			each enrollingWith: TesseraTrustSuite masterSecretName announcing: [ :line | lines add: line ] ] ].
	keepers do: [ :each | each instVarNamed: 'port' put: port ]
]

{ #category : #fixtures }
TesseraNewSecretTest >> stepsAt: aName [
	^ TesseraTrustSetup disk: (self diskOf: aName) suite: (self suiteOf: aName)
]

{ #category : #helpers }
TesseraNewSecretTest >> storeOf: aName number: aNumber [
	self carry: aName number: aNumber.
	(self stepsAt: aName) takeIn: aName , '.prov'.
	^ self openStoreOf: aName
]

{ #category : #fixtures }
TesseraNewSecretTest >> suiteOf: aName [
	"The runtime's directories as the process of that machine finds them."
	^ TesseraDirectoriesSuite keys: (rings at: aName ifAbsentPut: [ Set new ]) secrets: (self secretsOf: aName)
]

{ #category : #tests }
TesseraNewSecretTest >> testALostMasterSecret [
	"§7.10, 'A lost master secret', in its order. node-4 is the peer. node-6 and node-7 have a key rotation under way, whose first request was lost before the issuer read it: node-6 stays in reach, and is given its secret within a rotation period; node-7 is away for two, so that its credential is below the floor. The master secret is lost, the authority starts without it, and everybody renews; then the operator makes another, and everybody renews again under the credentials they have, before any new secret was carried.

	Then the secrets come. node-5 goes on as it was; node-6 rotates; node-7, refused by its peer and by the issuer until then, rotates and comes back, by itself. Nobody enrolled again, nobody is marked, and the floor lists the two credentials that the rotations replaced and no other."
	| peerKeeper var plain var within var after names keys floor said kept identities |
	names := #('node-4' 'node-5' 'node-6' 'node-7').
	peerKeeper := self stayingKeeperOf: 'node-4'.
	plain := self stayingKeeperOf: 'node-5'.
	within := self stayingKeeperOf: 'node-6'.
	after := self stayingKeeperOf: 'node-7'.
	self listenAs: peerKeeper.
	keys := self keysOf: names.
	floor := authority issuer floor signed.
	{ within -> 'node-6'. after -> 'node-7' } do: [ :each |
		self order: each value.
		self loseAnswerOf: each key committed: false.
		self away: each key ].
	kept := { within. after } collect: [ :each | (each store rotation copyFrom: 1 to: 3) asArray ].

	"The loss: no request can be checked, and renewals go on."
	self atTheAuthority: [ :steps | (self secretsOf: 'authority') removeKey: TesseraTrustSuite masterSecretName ].
	self back: within.
	self untilRenewed: { peerKeeper. plain. within }.
	self turnEpoch.
	self untilRenewed: { peerKeeper. plain. within }.
	self assert: (authority issuer standingOf: 'node-5' utf8Encoded) size equals: 2.

	"The act."
	said := self atTheAuthority: [ :steps | steps replaceLostMasterSecret ].
	self assert: said equals: 'a new enrollment master secret; to carry: node-4.prov and node-4.p2, node-5.prov and node-5.p2, node-6.prov and node-6.p2, node-7.prov and node-7.p2'.
	self assert: (self keysOf: names) equals: keys.
	self assert: (names allSatisfy: [ :each | (authority issuer enrollmentOf: each utf8Encoded) provisioning = 2 ]).
	self untilRenewed: { peerKeeper. plain. within }.
	self turnEpoch.
	self untilRenewed: { peerKeeper. plain. within }.
	self assert: authority issuer floor epoch equals: 2.
	self assert: authority issuer floor revoked isEmpty.
	self assert: self rotations equals: 0.
	self assert: within store isRotating.
	self assert: (self keysOf: names) equals: keys.

	"Under the old secret nothing is certified, whatever number it names, and nobody is marked."
	#(1 2) do: [ :number |
		self deny: (self as: (self copyOf: plain named: 'node-5') number: number secret: 'node-5.p1' ask: [ :asking | asking toEnroll: plain trust keyName ]).
		self deny: (self as: (self copyOf: plain named: 'node-5') number: number secret: 'node-5.p1' ask: [ :asking | asking toEnroll: 'theirs' ]) ].
	self assert: authority contestedMachines isEmpty.

	"node-7 comes back after its credential fell below the floor, without its secret."
	self assert: (authority issuer floor refuses: after trust credential).
	self back: after.
	self deny: (self peerTakes: after connections).
	self rounds: 100.
	self deny: after isStaying.
	self assert: after store isRotating.
	self assert: self rotations equals: 0.

	"The secrets."
	plain := self giveSecretTo: plain of: 'node-5'.
	self untilOneKey: plain of: 'node-5'.
	identities := { within trust credential identity. after trust credential identity }.
	within := self giveSecretTo: within of: 'node-6'.
	self assert: (within store rotation copyFrom: 1 to: 3) asArray = kept first.
	self untilOneKey: within of: 'node-6'.
	self deny: (self peerTakes: after connections).
	after := self giveSecretTo: after of: 'node-7'.
	self assert: (after store rotation copyFrom: 1 to: 3) asArray = (kept at: 2).
	self untilOneKey: after of: 'node-7'.
	self stepUntil: [ peerKeeper trust floor sequence = authority issuer floor sequence ].
	{ plain. within. after } do: [ :each | self assert: (self peerTakes: each connections) ].
	self assert: self rotations equals: 2.
	self assert: ((self keysOf: names) copyFrom: 1 to: 2) equals: (keys copyFrom: 1 to: 2).
	self assert: (names allSatisfy: [ :each | (self issued: 1 to: each) = 1 ]).
	self assert: (authority issuer floor revoked allSatisfy: [ :each | each ~= (authority issuer standingOf: 'node-5' utf8Encoded) first first ]).
	self assert: (authority issuer floor revoked includes: identities first).
	self assert: ((authority journal records select: [ :each | #(92 93 96 102) includes: each first ]) collect: [ :each | each first ]) asArray equals: #(92 92 92 92 92) asArray.
	self assert: floor = authority issuer floor signed equals: false
]

{ #category : #tests }
TesseraNewSecretTest >> testASecondPartyWithANewSecret [
	"§7.10, 'A lost master secret', the last sentence: someone has a copy of node-5's new secret and a pair of its own. It is refused beside the machine's credential, which stands, and at a lapse, while the machine is away; each request sets the mark, since the secret verified it. Then the machine comes back over its own key."
	| var keeper thief key |
	keeper := self stayingKeeperOf: 'node-5'.
	key := keeper trust credential publicKey.
	self atTheAuthority: [ :steps |
		(self secretsOf: 'authority') removeKey: TesseraTrustSuite masterSecretName.
		steps replaceLostMasterSecret ].
	keeper := self giveSecretTo: keeper of: 'node-5'.
	self untilOneKey: keeper of: 'node-5'.
	self away: keeper.
	thief := self copyOf: keeper named: 'node-5'.
	#(#beside #lapsed) do: [ :when |
		when == #lapsed ifTrue: [ self turnEpoch; turnEpoch ].
		self assert: (self standingOf: 'node-5') > 0 equals: when == #beside.
		self assert: authority contestedMachines isEmpty.
		self deny: (self as: thief number: 2 secret: 'node-5.p2' ask: [ :asking | asking toEnroll: 'theirs' ]).
		self assert: authority contestedMachines asArray equals: { 'node-5' utf8Encoded }.
		authority issuer clearMarkOf: 'node-5' utf8Encoded.
		self deny: (self as: thief number: 2 secret: 'node-5.p2' ask: [ :asking | asking toRotateFrom: 'theirs' to: 'theirs-2' order: ((self suite digest: #[1]) copyFrom: 1 to: 16) ]).
		self assert: authority contestedMachines asArray equals: { 'node-5' utf8Encoded }.
		authority issuer clearMarkOf: 'node-5' utf8Encoded.
		self assert: (authority issuer enrollmentOf: 'node-5' utf8Encoded) certifiedKey equals: key ].
	self back: keeper.
	self stepUntil: [ keeper isStaying and: [ keeper trust credential epoch = authority epoch ] ].
	self assert: keeper trust credential publicKey equals: key.
	self assert: (self issued: 1 to: 'node-5') equals: 2
]

{ #category : #helpers }
TesseraNewSecretTest >> untilRenewed: someKeepers [
	"Everybody goes on until each of the machines stays under a credential of the present epoch."
	self stepUntil: [ someKeepers allSatisfy: [ :each | each isStaying and: [ each trust credential epoch = authority epoch and: [ each trust floor sequence = authority issuer floor sequence ] ] ] ]
]

{ #category : #helpers }
TesseraNewSecretTest >> turnEpoch [
	"super, once the authority's clock has passed the present epoch's beginning: after a start it goes on from the last reading that a replay finds, which may be an earlier one."
	| epoch |
	epoch := authority epoch.
	[ super turnEpoch.
	authority epoch > epoch ] whileFalse: [ SystemClock sleepMillis: 2 ]
]
