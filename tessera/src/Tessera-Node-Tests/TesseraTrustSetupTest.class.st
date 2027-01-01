"The steps by which an operator gives a deployment its keys and credentials out of band (TesseraTrustSetup; TESSERA §7.1, §6.5.3; TM7's slice 7e), each machine a disk of its own and the operator carrying the files: afterwards every machine judges every other's credential; a step run again changes nothing; a step that stopped before any change of the disk is completed by running it again, and one machine gets one credential; a damaged, foreign or exchanged file is refused; and the authority that starts again signs its statements under the machine's credential. Two cases have the machines enroll in band after the operator's steps for it (slice 7f); three are of an enrollment master secret that was lost and the new secrets that follow (§6.5.3, 'A new secret'; slice 7o). Some run with TS-1's true keys."
Class {
	#name : #TesseraTrustSetupTest,
	#superclass : #TesseraTrustTestCase,
	#instVars : [ 'suite', 'root', 'authority', 'nodes' ],
	#category : 'Tessera-Node-Tests'
}

{ #category : #helpers }
TesseraTrustSetupTest >> authorityAgain [
	^ TesseraAuthorityMain issuingAuthorityOn: authority suite: self suite
]

{ #category : #steps }
TesseraTrustSetupTest >> beginAuthority [
	"The steps before any other machine's; what each answers."
	| made certified |
	(self on: root) makeRoot.
	self carry: 'root.pub' from: root to: authority.
	made := (self on: authority) makeIssuerFor: 'shop' machine: 'authority' root: 'root.pub'.
	self carry: 'issuer.req' from: authority to: root.
	certified := (self on: root) certifyIssuer: 'issuer.req'.
	self carry: 'issuer.cert' from: root to: authority.
	^ { made. certified. (self on: authority) beginIssuer: 'issuer.cert' voters: 3 leaseMillis: 20000 homes: 1 }
]

{ #category : #fixtures }
TesseraTrustSetupTest >> carry: aFileName from: aDisk to: anotherDisk [
	anotherDisk replace: aFileName bytes: (aDisk bytesOf: aFileName)
]

{ #category : #helpers }
TesseraTrustSetupTest >> checkEveryPair [
	"Each machine judges what every other shows as it would at an opening."
	| trusts |
	trusts := ({ authority } , nodes) collect: [ :each | self trustOn: each ].
	trusts do: [ :mine | trusts do: [ :theirs |
		self assert: (mine judge: theirs credential signed issuer: (mine issuerFrom: theirs issuer signed)) machineId equals: theirs machineId.
		self assert: (mine meetFloor: theirs floor signed issuer: mine issuer) sequence equals: 1 ] ].
	self assert: (trusts first credential hasRoleKind: 2 scope: nil).
	self assert: (trusts last credential hasRoleKind: 1 scope: 1).
	self deny: (trusts last credential hasRoleKind: 2 scope: nil)
]

{ #category : #steps }
TesseraTrustSetupTest >> enroll: aNumber [
	"The steps of one machine; what each answers."
	| disk name made admitted |
	disk := nodes at: aNumber.
	name := self nameOf: aNumber.
	self carry: 'root.pub' from: root to: disk.
	made := (self on: disk) makeMachine: name deployment: 'shop' issuerMachine: 'authority' root: 'root.pub'.
	self carry: name , '.req' from: disk to: authority.
	admitted := (self on: authority) admit: name , '.req' roles: self roles.
	self carry: name , '.cred' from: authority to: disk.
	^ { made. admitted. (self on: disk) install: name , '.cred' }
]

{ #category : #fixtures }
TesseraTrustSetupTest >> nameOf: aNumber [
	^ 'node-' , aNumber printString
]

{ #category : #fixtures }
TesseraTrustSetupTest >> on: aDisk [
	"The steps of a process on aDisk."
	^ TesseraTrustSetup disk: aDisk suite: self suite
]

{ #category : #fixtures }
TesseraTrustSetupTest >> roles [
	^ { TesseraTrustRecords replicaOfGroup: 1 }
]

{ #category : #running }
TesseraTrustSetupTest >> setUp [
	root := TesseraMemoryDisk empty.
	authority := TesseraStoppingDisk empty.
	nodes := { TesseraMemoryDisk empty. TesseraMemoryDisk empty }
]

{ #category : #fixtures }
TesseraTrustSetupTest >> suite [
	^ suite isNil ifTrue: [ super suite ] ifFalse: [ suite ]
]

{ #category : #tests }
TesseraTrustSetupTest >> testADeploymentIsCertifiedOutOfBand [
	| answers machine |
	answers := self beginAuthority.
	self assert: answers first equals: ((self on: root) makeRoot) , '; ' , (answers at: 2).
	self assert: ((answers at: 3) beginsWith: 'credential of authority, epoch 1, ').
	1 to: nodes size do: [ :index | | enrolled |
		enrolled := self enroll: index.
		self assert: enrolled first equals: (self on: root) makeRoot.
		self assert: (enrolled at: 2) equals: (enrolled at: 3) ].
	self checkEveryPair.
	machine := self authorityAgain issuer enrollmentOf: 'node-1' utf8Encoded.
	self assert: machine provisioning equals: 1.
	self assert: ((self authorityAgain issuer standingOf: 'node-1' utf8Encoded) first at: 5) equals: 5
]

{ #category : #tests }
TesseraTrustSetupTest >> testAStepRunAgainChangesNothing [
	| first enrolled size |
	first := self beginAuthority.
	enrolled := self enroll: 1.
	size := self authorityAgain journal size.
	self assert: self beginAuthority equals: first.
	self assert: (self enroll: 1) equals: enrolled.
	self assert: self authorityAgain journal size equals: size.
	self assert: (TesseraTrustJournal onDisk: authority) size equals: 5.
	self assert: (TesseraTrustJournal onDisk: (nodes at: 1)) size equals: 5
]

{ #category : #helpers }
TesseraTrustSetupTest >> completeStepsStoppedFrom: aStart [
	"The authority's process stops before its change of the disk after aStart, and before every third one from there on, and the operator runs the steps again from the first. Three tests share the changes, since each one costs a deployment set up anew."
	| var count var stopped |
	count := aStart.
	stopped := true.
	[ stopped ] whileTrue: [
		| facts |
		self setUp.
		authority changesLeft: count.
		stopped := [ self beginAuthority. self enroll: 1. (self on: authority) expect: 'node-3' roles: self roles. false ] on: TesseraAuthorityUnavailable do: [ :e | e return: true ].
		authority changesLeft: nil.
		self beginAuthority.
		self enroll: 1; enroll: 2.
		(self on: authority) expect: 'node-3' roles: self roles.
		self checkEveryPair.
		facts := self authorityAgain.
		self assert: (facts issuer enrollmentOf: 'node-3' utf8Encoded) provisioning equals: 1.
		#('authority' 'node-1' 'node-2') do: [ :each | self assert: (facts issuer standingOf: each utf8Encoded) size equals: 1 ].
		self assert: facts issuer contestedMachines isEmpty.
		count := count + 3 ].
	self assert: count > 15
]

{ #category : #tests }
TesseraTrustSetupTest >> testAStepThatStoppedIsCompleted [
	self completeStepsStoppedFrom: 0
]

{ #category : #tests }
TesseraTrustSetupTest >> testAStepThatStoppedIsCompletedAtTheNextChange [
	self completeStepsStoppedFrom: 1
]

{ #category : #tests }
TesseraTrustSetupTest >> testAStepThatStoppedIsCompletedAtTheOneAfter [
	self completeStepsStoppedFrom: 2
]

{ #category : #tests }
TesseraTrustSetupTest >> testWhatIsRefused [
	"A damaged file, a file of another kind, an issuer of another root or over another key, a second issuer, a machine's request over another key than the one certified, for other roles or for another deployment, and another machine's credential."
	| other bytes |
	self beginAuthority.
	self enroll: 1.
	other := TesseraMemoryDisk empty.
	bytes := root bytesOf: 'root.pub'.
	other replace: 'root.pub' bytes: (bytes copyFrom: 1 to: bytes size - 1) , #[0].
	self should: [ (self on: other) makeMachine: 'node-3' deployment: 'shop' issuerMachine: 'authority' root: 'root.pub' ] raise: TesseraTrustRefused.
	self should: [ (self on: other) makeMachine: 'node-3' deployment: 'shop' issuerMachine: 'authority' root: 'missing' ] raise: TesseraTrustRefused.
	self should: [ (self on: authority) admit: 'issuer.req' roles: self roles ] raise: TesseraTrustRefused.
	self should: [ (self on: authority) admit: 'node-1.req' roles: { TesseraTrustRecords journal } ] raise: TesseraAuthorityRefused.
	other replace: 'issuer.req' bytes: (TesseraFileStore recordOf: (TesseraTce encode: { 'issuer request' utf8Encoded. 1. 'shop' utf8Encoded. 1. self suite publicKeyOf: 'thief' })).
	self carry: 'issuer.req' from: other to: root.
	self should: [ (self on: root) certifyIssuer: 'issuer.req' ] raise: TesseraTrustRefused.
	(self on: other) makeRoot; certifyIssuer: 'issuer.req'.
	self carry: 'issuer.cert' from: other to: authority.
	self should: [ (self on: authority) beginIssuer: 'issuer.cert' voters: 3 leaseMillis: 20000 homes: 1 ] raise: TesseraAuthorityRefused.
	self carry: 'node-1.cred' from: authority to: (nodes at: 2).
	self should: [ (self on: (nodes at: 2)) install: 'node-1.cred' ] raise: TesseraTrustRefused.
	{ 'node-1' -> 'shop'. 'node-3' -> 'other' } do: [ :each |
		authority replace: 'x.req' bytes: (TesseraFileStore recordOf: (TesseraTce encode: { 'machine request' utf8Encoded. 1. each value utf8Encoded. 1. each key utf8Encoded. self suite publicKeyOf: 'thief' })).
		self should: [ (self on: authority) admit: 'x.req' roles: self roles ] raise: TesseraAuthorityRefused, TesseraTrustRefused ].
	self assert: self authorityAgain issuer contestedMachines asArray equals: { 'node-1' utf8Encoded }
]

{ #category : #tests }
TesseraTrustSetupTest >> testWithTrueKeys [
	"TS-1: seven signatures and as many public keys, over the pairs of one directory; the operator's root signs once. Afterwards each machine's process may start (TesseraTrustStore standingOn:suite:), a machine without its key or without a credential may not."
	| names |
	SystemTrust hasKeys ifFalse: [ ^ self skip: 'no directory of keys is granted (manytalk test grants a scratch one)' ].
	suite := TesseraSignedSuite new.
	names := #('root' 'issuer' 'authority' 'node-1' 'node-2').
	names do: [ :each | suite destroyKey: each ].
	[ | again |
	self beginAuthority.
	self enroll: 1; enroll: 2.
	self checkEveryPair.
	again := self authorityAgain.
	self assert: (TesseraStatement fromSigned: (again issueSessionTo: 'shop' utf8Encoded)) signerIdentity equals: (self trustOn: authority) credential identity.
	again checkStanding.
	nodes do: [ :each | self assert: (TesseraTrustStore standingOn: each suite: suite) isCertified ].
	self should: [ TesseraTrustStore standingOn: root suite: suite ] raise: TesseraTrustRefused.
	suite destroyKey: 'node-2'.
	self should: [ TesseraTrustStore standingOn: (nodes at: 2) suite: suite ] raise: TesseraTrustRefused.
	suite destroyKey: 'issuer'.
	self should: [ again checkStanding ] raise: TesseraTrustRefused ] ensure: [ names do: [ :each | suite destroyKey: each ] ]
]

{ #category : #helpers }
TesseraTrustSetupTest >> trustOn: aDisk [
	"What the machine of aDisk trusts now: the authority's in the lineage that its journal names, any other's in the last one it was provisioned for."
	^ aDisk == authority
		ifTrue: [ self authorityAgain trust ]
		ifFalse: [ (TesseraTrustStore newestOn: aDisk suite: self suite) trust ]
]

{ #category : #steps }
TesseraTrustSetupTest >> expect: aNumber [
	"The steps that let a machine enroll in band; what each answers."
	| disk name expected |
	disk := nodes at: aNumber.
	name := self nameOf: aNumber.
	expected := (self on: authority) expect: name roles: self roles.
	self carry: name , '.prov' from: authority to: disk.
	^ { expected. (self on: disk) takeIn: name , '.prov' }
]

{ #category : #steps }
TesseraTrustSetupTest >> enrollInBand: aNumber [
	"The authority that starts again on its disk, and the machine's process that asks it once, stepped in turn; the machine's store."
	| served store loop connections port |
	served := self authorityAgain.
	loop := TesseraAuthorityLoop authority: served home: 1 inbox: nil connections: (TesseraConnections trust: served trust).
	loop enrollingWith: served masterSecretName announcing: [ :line | self fail: line ].
	port := loop listenOn: 0.
	store := TesseraTrustStore newestOn: (nodes at: aNumber) suite: self suite.
	connections := TesseraConnections trust: store trust.
	^ [ | link |
		link := connections askAt: port millis: 2000 with: [ :exporter | store enrollmentOver: exporter ].
		self assert: ((1 to: 2000) anySatisfy: [ :round |
			TesseraConnections wait: { loop connections. connections } millis: 5.
			loop pass.
			connections step.
			link isClosed ]) description: 'the connection ends'.
		store ] ensure: [
			connections close.
			loop stop ]
]

{ #category : #tests }
TesseraTrustSetupTest >> testAMachineEnrollsAfterTheOperatorsSteps [
	"§6.5.3, 'Provisioning' and 'Enrollment': the operator carries the public file and the secret, compares the root's digest, and the machine's process does the rest. A step run again changes nothing; an enrolled machine is not provisioned again; another machine's file and a damaged one are refused."
	| first store bytes |
	self beginAuthority.
	(self on: authority) makeEnrollmentSecret.
	first := self expect: 1.
	self assert: first first equals: 'provisioned node-1 under number 1, its secret node-1.p1'.
	self assert: (first at: 2) equals: ((self on: root) makeRoot) , '; the secret node-1.p1 is here'.
	self assert: (self expect: 1) equals: first.
	store := self enrollInBand: 1.
	self assert: store isCertified.
	self assert: store provisioning equals: 1.
	self assert: (self authorityAgain issuer enrollmentOf: 'node-1' utf8Encoded) certifiedKey equals: store trust credential publicKey.
	self should: [ (self on: authority) expect: 'node-1' roles: self roles ] raise: TesseraAuthorityRefused.
	self expect: 2.
	self enrollInBand: 2.
	self checkEveryPair.
	self should: [ (self on: authority) forget: TesseraTrustSuite masterSecretName ] raise: TesseraTrustRefused.
	self carry: 'node-2.prov' from: authority to: (nodes at: 1).
	self should: [ (self on: (nodes at: 1)) takeIn: 'node-2.prov' ] raise: TesseraTrustRefused.
	bytes := authority bytesOf: 'node-2.prov'.
	(nodes at: 1) replace: 'node-2.prov' bytes: (bytes copyFrom: 1 to: bytes size - 1) , #[0].
	self should: [ (self on: (nodes at: 1)) takeIn: 'node-2.prov' ] raise: TesseraTrustRefused
]

{ #category : #tests }
TesseraTrustSetupTest >> testEnrollingWithTrueKeys [
	"TS-1, over the pairs and secrets of one process's directories: nobody is provisioned before the master secret is made; the secret that the operator carries is the one the issuer derives; a machine whose secret is another gets nothing."
	| names secrets |
	(SystemTrust hasKeys and: [ SystemTrust hasSecrets ]) ifFalse: [ ^ self skip: 'no directories of keys and secrets are granted (manytalk test grants scratch ones)' ].
	suite := TesseraSignedSuite new.
	names := #('root' 'issuer' 'authority' 'node-1.1' 'node-2.1').
	secrets := { TesseraTrustSuite masterSecretName. 'node-1.p1'. 'node-2.p1' }.
	names do: [ :each | suite destroyKey: each ].
	secrets do: [ :each | suite destroySecret: each ].
	[ self beginAuthority.
	self should: [ (self on: authority) expect: 'node-1' roles: self roles ] raise: TesseraTrustRefused.
	(self on: authority) makeEnrollmentSecret.
	self expect: 1; expect: 2.
	self assert: (self enrollInBand: 1) isCertified.
	(self on: authority) forget: 'node-2.p1'.
	self deny: (suite holdsSecret: 'node-2.p1').
	self should: [ TesseraCredentialKeeper startOn: (nodes at: 2) suite: suite at: 1 telling: [ :why | self assert: (why includesSubstring: 'node-2.p1') ] ] raise: TesseraTrustRefused.
	suite makeSecret: 'node-2.p1'.
	self deny: (self enrollInBand: 2) isCertified.
	(self on: authority) forget: 'node-2.p1'.
	self expect: 2.
	self assert: (self enrollInBand: 2) isCertified.
	self checkEveryPair ] ensure: [
		names do: [ :each | suite destroyKey: each ].
		secrets do: [ :each | suite destroySecret: each ] ]
]

{ #category : #tests }
TesseraTrustSetupTest >> testRotatingWithTrueKeys [
	"TS-1, over the pairs and secrets of one process's directories (§6.5.3, 'Key rotation'; TM7's slice 7h): a machine that stays hears of the order, and its request carries both signatures and the code of its secret; the pair that was replaced is in the directory no more, and the new one opens a channel. The authority's own machine does the same without a connection, and what it states then verifies under the new key."
	| var store var served secrets var loop var keeper var until var order names |
	(SystemTrust hasKeys and: [ SystemTrust hasSecrets ]) ifFalse: [ ^ self skip: 'no directories of keys and secrets are granted (manytalk test grants scratch ones)' ].
	suite := TesseraSignedSuite new.
	names := #('root' 'issuer' 'authority' 'authority.1' 'authority.l2' 'node-1' 'node-1.1' 'node-1.2').
	secrets := { TesseraTrustSuite masterSecretName. 'node-1.p1' }.
	names do: [ :each | suite destroyKey: each ].
	secrets do: [ :each | suite destroySecret: each ].
	[ | var old signer |
	self beginAuthority.
	(self on: authority) makeEnrollmentSecret.
	self expect: 1.
	served := self authorityAgain.
	loop := TesseraAuthorityLoop authority: served home: 1 inbox: nil connections: (TesseraConnections trust: served trust).
	loop enrollingWith: TesseraTrustSuite masterSecretName announcing: [ :line | self fail: line ].
	store := TesseraTrustStore on: (TesseraTrustJournal onDisk: (nodes at: 1)) suite: suite.
	keeper := TesseraCredentialKeeper store: store at: (loop listenOn: 0) telling: [ :line | self assert: (line includesSubstring: 'key was changed') ].
	keeper staying: true.
	until := [ :block |
		self assert: ((1 to: 2000) anySatisfy: [ :round |
			TesseraConnections wait: { loop connections. keeper connections } millis: 5.
			loop pass.
			keeper connections step.
			keeper step.
			block value ]) ].
	until value: [ keeper isStaying ].
	old := store trust keyName.
	self assert: (suite holdsKey: old).
	order := served issuer order: 'node-1' utf8Encoded caller: 'operator' utf8Encoded key: #[1].
	loop tellOrdersTo: 'node-1' utf8Encoded.
	until value: [ keeper isStaying and: [ store isRotating not and: [ store hasRetiredKeys not and: [ store trust keyName ~= old ] ] ] ].
	self deny: (suite holdsKey: old).
	self assert: (suite publicKeyOf: store trust keyName) equals: (served issuer enrollmentOf: 'node-1' utf8Encoded) certifiedKey.
	self assert: (served issuer ordersOf: 'node-1' utf8Encoded) isEmpty.
	old := served keyName.
	served issuer order: served trust machineId caller: 'operator' utf8Encoded key: #[2].
	served turn.
	self deny: (suite holdsKey: old).
	signer := served credential.
	(TesseraStatement fromSigned: (served issueSessionTo: 'shop' utf8Encoded)) verifiedWith: suite signer: signer floor: served issuer floor roleKind: 2.
	until value: [ keeper isStaying and: [ store trust authorities first identity = signer identity ] ].
	keeper connections close.
	loop stop.
	(TesseraTrustStore standingOn: (nodes at: 1) suite: suite) trust.
	self authorityAgain checkStanding ] ensure: [
		names do: [ :each | suite destroyKey: each ].
		secrets do: [ :each | suite destroySecret: each ] ]
]

{ #category : #tests }
TesseraTrustSetupTest >> testTheOperatorStatesTheSessionRate [
	"§1.5 L824 (TM7's slice 7o): the deployment states its session rate at the authority's machine, whose process does not run; the authority that starts there next keeps it, and until it is stated the profile's stands."
	self beginAuthority.
	self assert: self authorityAgain sessionRate equals: TesseraProfile sessionRate.
	self assert: ((self on: authority) sessionRate: 20) equals: 'at most 20 sessions a minute to one caller'.
	self assert: self authorityAgain sessionRate equals: 20.
	self should: [ (self on: authority) sessionRate: 0 ] raise: TesseraAuthorityRefused.
	self assert: self authorityAgain sessionRate equals: 20
]

{ #category : #'tests - a new secret' }
TesseraTrustSetupTest >> testNewSecretsAfterALoss [
	"§6.5.3, 'A new secret': node-1 is enrolled, node-2 has its secret and has not enrolled, node-3 was excluded. A master secret that is there is never replaced, nor is one that no directory could show; and once it is missing makeEnrollmentSecret does not make another under the old numbers, nor is anybody provisioned. The act gives node-1 and node-2 a new number and secret, nothing to node-3, and nothing to the authority's own machine, which has none; it names a machine that no file can be named after. node-1 takes its file in and keeps its key pair, node-2 makes another for its first enrollment; the file of the number before is refused then, and the step run again changes nothing."
	| secrets steps var size store key said var old |
	secrets := self loseNothingYet.
	steps := self on: authority.
	self expect: 1; expect: 2.
	key := (self enrollInBand: 1) trust credential publicKey.
	steps expect: 'node-3' roles: self roles.
	self authorityAgain issuer exclude: 'node-3' utf8Encoded; provision: 'node 9' utf8Encoded roles: self roles.
	size := self authorityAgain journal size.
	self should: [ steps replaceLostMasterSecret ] raise: TesseraAuthorityRefused.
	self should: [ (TesseraTrustSetup disk: authority suite: TesseraOpenSuite open) replaceLostMasterSecret ] raise: TesseraAuthorityRefused.
	self assert: steps makeEnrollmentSecret equals: 'the enrollment master secret is here'.
	old := secrets removeKey: TesseraTrustSuite masterSecretName.
	self should: [ steps makeEnrollmentSecret ] raise: TesseraAuthorityRefused.
	self should: [ steps expect: 'node-4' roles: self roles ] raise: TesseraTrustRefused.
	self deny: (secrets includesKey: TesseraTrustSuite masterSecretName).
	self assert: self authorityAgain journal size equals: size.

	said := steps replaceLostMasterSecret.
	self assert: said equals: 'a new enrollment master secret; to carry: node-1.prov and node-1.p2, node-2.prov and node-2.p2; no files for node 9'.
	self assert: self authorityAgain journal size equals: size + 1.
	self deny: (secrets at: TesseraTrustSuite masterSecretName) = old.
	self deny: (secrets at: 'node-1.p1') = (secrets at: 'node-1.p2').
	self assert: (self authorityAgain issuer enrollmentOf: 'node-3' utf8Encoded) provisioning equals: 1.
	self assert: (self authorityAgain issuer enrollmentOf: 'authority' utf8Encoded) provisioning equals: 2.
	self authorityAgain checkStanding.
	old := secrets at: TesseraTrustSuite masterSecretName.
	self assert: steps replaceLostMasterSecret equals: said.
	self assert: self authorityAgain journal size equals: size + 1.
	self assert: (secrets at: TesseraTrustSuite masterSecretName) = old.

	"node-2 asks with what it has, and in vain; both take their files in, twice."
	self deny: (self enrollInBand: 2) isCertified.
	#(1 2) do: [ :each | | file before |
		file := (self nameOf: each) , '.prov'.
		before := (nodes at: each) bytesOf: file.
		self carry: file from: authority to: (nodes at: each).
		size := (TesseraTrustJournal onDisk: (nodes at: each)) size.
		2 timesRepeat: [
			self assert: ((self on: (nodes at: each)) takeIn: file) equals: ((self on: root) makeRoot) , '; the secret ' , (self nameOf: each) , '.p2 is here; ' , (#('its key pair stays' 'it takes a new key pair') at: each) ].
		self assert: (TesseraTrustJournal onDisk: (nodes at: each)) size equals: size + each.
		(nodes at: each) replace: file bytes: before.
		self should: [ (self on: (nodes at: each)) takeIn: file ] raise: TesseraTrustRefused ].
	store := self enrollInBand: 1.
	self assert: store provisioning equals: 2.
	self assert: store trust credential publicKey equals: key.
	self assert: (self enrollInBand: 2) isCertified.
	self checkEveryPair.
	self assert: (steps expect: 'node-3' roles: self roles) equals: 'provisioned node-3 under number 2, its secret node-3.p2'.
	self assert: (steps expect: 'node-4' roles: self roles) equals: 'provisioned node-4 under number 1, its secret node-4.p1'.
	self assert: self authorityAgain issuer contestedMachines isEmpty
]

{ #category : #'tests - a new secret' }
TesseraTrustSetupTest >> testAStoppedReplacementIsCompleted [
	"The step stops before each of its changes of the disk, or where the directory of secrets fails, after the numbers went up; run again it ends with every number, secret and file agreeing. The master secret is made once: a second run finds it. Afterwards both machines enroll with what they were brought."
	| var count var stopped |
	count := 0.
	stopped := true.
	[ stopped ] whileTrue: [ | secrets steps master ring issuer number raised |
		self setUp.
		secrets := self loseNothingYet.
		steps := self on: authority.
		self expect: 1; expect: 2.
		self enrollInBand: 1.
		secrets removeKey: TesseraTrustSuite masterSecretName.
		ring := suite instVarNamed: 'ring'.
		count = 0
			ifTrue: [
				ring add: #broken.
				self should: [ steps replaceLostMasterSecret ] raise: TesseraTrustUnavailable.
				ring remove: #broken ]
			ifFalse: [
				authority changesLeft: count - 1.
				stopped := [ steps replaceLostMasterSecret. false ] on: TesseraAuthorityUnavailable do: [ :e | e return: true ].
				authority changesLeft: nil ].
		master := secrets at: TesseraTrustSuite masterSecretName ifAbsent: [ nil ].
		raised := (self authorityAgain issuer enrollmentOf: (self nameOf: 1) utf8Encoded) provisioning = 2.
		steps replaceLostMasterSecret.
		master isNil ifFalse: [ self assert: (secrets at: TesseraTrustSuite masterSecretName) = master ].
		issuer := self authorityAgain issuer.
		number := (raised and: [ master isNil ]) ifTrue: [ 3 ] ifFalse: [ 2 ].
		#(1 2) do: [ :each | | name |
			name := self nameOf: each.
			self assert: (issuer enrollmentOf: name utf8Encoded) provisioning equals: number.
			self carry: name , '.prov' from: authority to: (nodes at: each).
			self assert: (((self on: (nodes at: each)) takeIn: name , '.prov') endsWith: '.p' , number printString , ' is here; ' , (#('its key pair stays' 'it takes a new key pair') at: each)).
			self assert: (self enrollInBand: each) isCertified ].
		self checkEveryPair.
		self assert: self authorityAgain issuer contestedMachines isEmpty.
		count := count + 1 ].
	self assert: count > 4
]

{ #category : #'tests - a new secret' }
TesseraTrustSetupTest >> testANewSecretForAMachineThatMissedItsProvisioning [
	"node-1 was excluded and provisioned again, and the master secret was lost before the operator had carried the file there. The file of the new secret says that the issuer's record holds no key of node-1, which takes another key pair, as it must: the issuer certifies the old one no more, and would mark the record for it."
	| secrets old issuer store |
	secrets := self loseNothingYet.
	self expect: 1.
	old := (self enrollInBand: 1) trust credential.
	issuer := self authorityAgain issuer.
	issuer revoke: old identity caller: 'ops' utf8Encoded key: #[1].
	(self on: authority) expect: 'node-1' roles: self roles.
	secrets removeKey: TesseraTrustSuite masterSecretName.
	(self on: authority) replaceLostMasterSecret.
	self carry: 'node-1.prov' from: authority to: nodes first.
	self assert: (((self on: nodes first) takeIn: 'node-1.prov') endsWith: '; the secret node-1.p3 is here; it takes a new key pair').
	store := self enrollInBand: 1.
	self assert: store isCertified.
	self assert: store provisioning equals: 3.
	self deny: store trust credential publicKey = old publicKey.
	self assert: self authorityAgain issuer contestedMachines isEmpty
]

{ #category : #'tests - a new secret' }
TesseraTrustSetupTest >> testANewSecretForAMachineThatHasNotEnrolled [
	"§6.5.3, 'A new secret': the issuer's record of node-1 holds no certified key, so that node-1 makes a key pair for its first enrollment, whatever it held, and the window that its provisioning opened stays open under the new number. The same file again changes nothing, and that of the first provisioning is refused. For node-2, which has enrolled, the file says that its key pair stays: a machine that holds none of its own refuses it."
	| secrets var store old made |
	secrets := self loseNothingYet.
	self expect: 1; expect: 2.
	self enrollInBand: 2.
	store := TesseraTrustStore on: (TesseraTrustJournal onDisk: nodes first) suite: suite.
	old := store publicKeyOf: store keyToEnroll.
	secrets removeKey: TesseraTrustSuite masterSecretName.
	(self on: authority) replaceLostMasterSecret.
	self assert: (self authorityAgain issuer enrollmentOf: 'node-1' utf8Encoded) certifiedKey isNil.
	nodes first replace: 'first.prov' bytes: (nodes first bytesOf: 'node-1.prov').
	self carry: 'node-1.prov' from: authority to: nodes first.
	2 timesRepeat: [
		self assert: (((self on: nodes first) takeIn: 'node-1.prov') endsWith: '; the secret node-1.p2 is here; it takes a new key pair').
		store := TesseraTrustStore on: (TesseraTrustJournal onDisk: nodes first) suite: suite.
		self assert: store keyNames size equals: 2 ].
	made := store publicKeyOf: store keyToEnroll.
	self deny: made = old.
	self should: [ (self on: nodes first) takeIn: 'first.prov' ] raise: TesseraTrustRefused.
	store := self enrollInBand: 1.
	self assert: store trust credential publicKey equals: made.
	self assert: self authorityAgain issuer contestedMachines isEmpty.
	self carry: 'node-2.prov' from: authority to: root.
	self should: [ (self on: root) takeIn: 'node-2.prov' ] raise: TesseraTrustRefused
]

{ #category : #helpers }
TesseraTrustSetupTest >> loseNothingYet [
	"A deployment begun with its enrollment master secret, over one directory of keys and one of secrets for all its machines, as with true keys; the secrets, by name."
	| secrets |
	secrets := Dictionary new.
	suite := TesseraDirectoriesSuite keys: Set new secrets: secrets.
	self beginAuthority.
	(self on: authority) makeEnrollmentSecret.
	^ secrets
]

{ #category : #'tests - a new secret' }
TesseraTrustSetupTest >> testANewSecretWithTrueKeys [
	"TS-1, over the pairs and secrets of one process's directories: once the master secret was lost and another made, a machine is certified on the new secret and no more on the one before, whose file is still there; one that had not enrolled makes another key pair."
	| names secrets var key |
	(SystemTrust hasKeys and: [ SystemTrust hasSecrets ]) ifFalse: [ ^ self skip: 'no directories of keys and secrets are granted (manytalk test grants scratch ones)' ].
	suite := TesseraSignedSuite new.
	names := #('root' 'issuer' 'authority' 'node-1.1' 'node-2.1' 'node-2.2').
	secrets := { TesseraTrustSuite masterSecretName. 'node-1.p1'. 'node-2.p1'. 'node-1.p2'. 'node-2.p2' }.
	names do: [ :each | suite destroyKey: each ].
	secrets do: [ :each | suite destroySecret: each ].
	[ self beginAuthority.
	(self on: authority) makeEnrollmentSecret.
	self expect: 1; expect: 2.
	key := (self enrollInBand: 1) trust credential publicKey.
	self should: [ (self on: authority) replaceLostMasterSecret ] raise: TesseraAuthorityRefused.
	suite destroySecret: TesseraTrustSuite masterSecretName.
	(self on: authority) replaceLostMasterSecret.
	self deny: (self enrollInBand: 2) isCertified.
	#(1 2) do: [ :each | | file |
		file := (self nameOf: each) , '.prov'.
		self carry: file from: authority to: (nodes at: each).
		(self on: (nodes at: each)) takeIn: file.
		self assert: (self enrollInBand: each) isCertified ].
	self assert: (self trustOn: nodes first) credential publicKey equals: key.
	self checkEveryPair ] ensure: [
		names do: [ :each | suite destroyKey: each ].
		secrets do: [ :each | suite destroySecret: each ] ]
]

{ #category : #tests }
TesseraTrustSetupTest >> testADeploymentIsMadeWithinItsBound [
	"Appendix A, 'Credentials': a deployment begins at the authority's machine, and none begins with an identity of more than 256 bytes, counted in UTF-8: no key is made, and no file written."
	| name |
	(self on: root) makeRoot.
	self carry: 'root.pub' from: root to: authority.
	suite := TesseraDirectoriesSuite keys: Set new secrets: Dictionary new.
	name := (String new: TesseraProfile deploymentBound - 1 withAll: $d) , 'ä'.
	self should: [ (self on: authority) makeIssuerFor: name machine: 'authority' root: 'root.pub' ] raise: TesseraTrustRefused.
	self assert: (suite instVarNamed: 'ring') isEmpty.
	self assert: (authority sizeOf: 'issuer.req') isNil.
	(self on: authority) makeIssuerFor: (name copyFrom: 1 to: TesseraProfile deploymentBound - 1) , 'd' machine: 'authority' root: 'root.pub'.
	self assert: (authority sizeOf: 'issuer.req') notNil
]

{ #category : #restoring }
TesseraTrustSetupTest >> restoringAuthority [
	"The authority that starts again on its disk, told that it may restore, as an operator orders it."
	^ self authorityAgain
		restores: true;
		restoredBy: #('operator') bodiesGivenUpBy: #('keeper');
		yourself
]

{ #category : #restoring }
TesseraTrustSetupTest >> reserveNext [
	"node-1 makes a backup, and lineage 2 is reserved with a group on node-7 that starts from it."
	| served trust copy backup word |
	served := self restoringAuthority.
	trust := self trustOn: nodes first.
	copy := self suite digest: 'a copy' utf8Encoded.
	backup := TesseraBackupRecord suite: self suite suiteNumber profile: TesseraProfile channelProfile deployment: 'shop' utf8Encoded lineage: 1 group: 1 base: { 0. 0 } position: { 5. 1 } homes: { { 1. 1. 5. 5. copy } } entriesDigest: copy.
	word := self suite
		signRecord: (TesseraTrustRecords statementSuite: self suite suiteNumber deployment: 'shop' utf8Encoded lineage: 1 type: 11 signer: trust credential identity subject: { nil. nil. 1 } fence: { 7. 1 } body: backup digest)
		key: trust keyName.
	served registerBackup: backup bytes statement: word credential: trust credential signed.
	served reserveLineageFor: 1 groups: { { 2. { 'node-7' utf8Encoded }. backup digest } } caller: 'operator' utf8Encoded key: #[1]
]

{ #category : #restoring }
TesseraTrustSetupTest >> beginNextIssuer [
	"The three steps between the reservation and the fence; what each answers."
	| made certified |
	made := (self on: authority) makeNextIssuer.
	self carry: 'issuer.l2.req' from: authority to: root.
	certified := (self on: root) certifyIssuer: 'issuer.l2.req'.
	self carry: 'issuer.l2.cert' from: root to: authority.
	^ { made. certified. (self on: authority) beginNextIssuer: 'issuer.l2.cert' }
]

{ #category : #restoring }
TesseraTrustSetupTest >> fence [
	^ self restoringAuthority fenceLineage: 1 caller: 'operator' utf8Encoded key: #[2]
]

{ #category : #tests }
TesseraTrustSetupTest >> testTheStepsOfARestoration [
	"§6.4.3, §6.5.3: the operator carries the next issuer's request to the root and its certificate back; the present lineage goes on until the fence. Afterwards each machine is provisioned for lineage 2 in the directory it has, with another secret under the same number, and judges every other in it. A step run again changes nothing."
	| answers first request disk |
	self should: [ (self on: authority) makeNextIssuer ] raise: TesseraAuthorityRefused.
	self beginAuthority.
	(self on: authority) makeEnrollmentSecret.
	self expect: 1.
	self enrollInBand: 1.
	self should: [ (self on: authority) makeNextIssuer ] raise: TesseraAuthorityRefused.
	self reserveNext.
	answers := self beginNextIssuer.
	self assert: answers first equals: ((self on: root) makeRoot) , '; ' , (answers at: 2).
	self assert: (answers at: 3) equals: 'the issuer of lineage 2 has begun; the present lineage may be fenced'.
	self assert: self beginNextIssuer equals: answers.
	request := TesseraTce encode: { 'issuer request' utf8Encoded. self suite suiteNumber. 'shop' utf8Encoded. 2. self suite publicKeyOf: 'node-2' }.
	root replace: 'other.req' bytes: (TesseraFileStore recordOf: request).
	self should: [ (self on: root) certifyIssuer: 'other.req' ] raise: TesseraTrustRefused.
	self expect: 2.
	self assert: (self enrollInBand: 2) trust credential lineage equals: 1.
	self checkEveryPair.
	self fence.
	first := self expect: 1.
	self assert: first first equals: 'provisioned node-1 under number 1, its secret node-1.p1.l2'.
	self assert: (self expect: 1) equals: first.
	self assert: (TesseraTrustJournal lineagesOn: nodes first) equals: #(1 2) asArray.
	self assert: (self enrollInBand: 1) trust credential lineage equals: 2.
	disk := nodes at: 2.
	self carry: 'node-1.prov' from: authority to: disk.
	self should: [ (self on: disk) takeIn: 'node-1.prov' ] raise: TesseraTrustRefused.
	self assert: (self trustOn: disk) lineage equals: 1.
	self expect: 2; enrollInBand: 2.
	self checkEveryPair.
	self assert: ((nodes , { authority }) collect: [ :each | (self trustOn: each) lineage ]) asArray equals: #(2 2 2) asArray.
	self should: [ (self on: authority) forget: 'enrollment.l2' ] raise: TesseraTrustRefused.
	self assert: ((self on: authority) forget: 'node-1.p1.l2') equals: 'removed node-1.p1.l2'
]

{ #category : #helpers }
TesseraTrustSetupTest >> stopAtTheFenceFrom: aFirst [
	"The authority's process stops before a change of its disk that the last step and the fence make: after aFirst changes, after three more, and so on, until it needs no stop. Its next start serves the lineage that the journal names, certified in it and with the homes' new reservations, and the same order again finds the fence done or makes it: one fence, one credential. Answers how many changes there are at least."
	| var stops var done |
	stops := aFirst.
	done := false.
	[ done ] whileFalse: [ | var served |
		self setUp.
		self beginAuthority.
		self enroll: 1.
		self reserveNext.
		(self on: authority) makeNextIssuer.
		self carry: 'issuer.l2.req' from: authority to: root.
		(self on: root) certifyIssuer: 'issuer.l2.req'.
		self carry: 'issuer.l2.cert' from: root to: authority.
		authority changesLeft: stops.
		done := [ (self on: authority) beginNextIssuer: 'issuer.l2.cert'. self fence. true ] on: TesseraAuthorityUnavailable, TesseraLogFault, TesseraStoreRefused do: [ :e | e return: false ].
		authority changesLeft: nil.
		served := self authorityAgain.
		self assert: served credential lineage equals: served lineage.
		served lineage = 1 ifTrue: [ (self on: authority) beginNextIssuer: 'issuer.l2.cert' ].
		self assert: (TesseraStatement fromSigned: self fence) statementType equals: 4.
		served := self authorityAgain.
		self assert: { served lineage. served credential lineage. served lineages fences size. (served issuer standingOf: 'authority' utf8Encoded) size } equals: { 2. 2. 1. 1 }.
		self assert: (self trustOn: authority) credential signed equals: served credential signed.
		self assert: ((served rangesOf: 1) allSatisfy: [ :each | each notNil ]) description: 'after ' , stops printString , ' changes'.
		stops := stops + 3 ].
	^ stops
]

{ #category : #tests }
TesseraTrustSetupTest >> testAStopAtAnyChangeOfTheFence [
	self assert: (self stopAtTheFenceFrom: 0) > 8
]

{ #category : #tests }
TesseraTrustSetupTest >> testAStopAtAnyChangeOfTheFenceTheSecondThird [
	self assert: (self stopAtTheFenceFrom: 1) > 8
]

{ #category : #tests }
TesseraTrustSetupTest >> testAStopAtAnyChangeOfTheFenceTheLastThird [
	self assert: (self stopAtTheFenceFrom: 2) > 8
]

{ #category : #tests }
TesseraTrustSetupTest >> testAMachineNamedAsTheIssuersKey [
	"A machine's first key pair is named after it. Where that is the name of the issuer's, the pair made for the machine is not taken for the issuer's."
	(self on: root) makeRoot.
	self carry: 'root.pub' from: root to: authority.
	self should: [ (self on: authority) makeIssuerFor: 'shop' machine: 'issuer' root: 'root.pub' ] raise: TesseraTrustRefused
]

{ #category : #tests }
TesseraTrustSetupTest >> testAFenceNeedsBothKeyPairsOfTheNextLineage [
	"The issuer of lineage 2 has begun, and then its key pair is lost, or the one that the authority's machine made for itself there: after the fence nobody could certify a machine, or this one sign a statement. Neither is noticed by anything else, so the fence is refused."
	| ring |
	ring := Set with: 'root'.
	suite := TesseraKeyRingSuite over: ring.
	self beginAuthority.
	self enroll: 1.
	self reserveNext.
	self beginNextIssuer.
	self assert: (ring includes: 'issuer.l2').
	self assert: (ring includes: 'authority.l2').
	#('issuer.l2' 'authority.l2') do: [ :each |
		ring remove: each.
		self should: [ self fence ] raise: TesseraAuthorityRefused.
		self assert: self authorityAgain lineage equals: 1.
		ring add: each ].
	self fence.
	self assert: self authorityAgain keyName equals: 'authority.l2'
]

{ #category : #tests }
TesseraTrustSetupTest >> testARestorationWithTrueKeys [
	"TS-1, over the pairs and secrets of one process's directories: the root signs a second issuer, which has a key pair and an enrollment master secret of its own; after the fence, the keys of the old issuer destroyed, a machine that was provisioned for lineage 2 enrolls in band under a secret derived there, and every machine judges every other."
	| names secrets |
	(SystemTrust hasKeys and: [ SystemTrust hasSecrets ]) ifFalse: [ ^ self skip: 'no directories of keys and secrets are granted (manytalk test grants scratch ones)' ].
	suite := TesseraSignedSuite new.
	names := #('root' 'issuer' 'authority' 'node-1.1' 'issuer.l2' 'authority.l2' 'node-1' 'node-1.l2' 'node-2.l2').
	secrets := #('enrollment' 'enrollment.l2' 'node-1.p1' 'node-1.p1.l2' 'node-2.p1.l2').
	names do: [ :each | suite destroyKey: each ].
	secrets do: [ :each | suite destroySecret: each ].
	[ self beginAuthority.
	(self on: authority) makeEnrollmentSecret.
	self expect: 1.
	self assert: (self enrollInBand: 1) isCertified.
	self reserveNext.
	self deny: (suite holdsSecret: 'enrollment.l2').
	self beginNextIssuer.
	self assert: { suite holdsSecret: 'enrollment.l2'. suite holdsKey: 'issuer.l2' } equals: { true. true }.
	self deny: (suite publicKeyOf: 'issuer.l2') = (suite publicKeyOf: 'issuer').
	self fence.
	suite destroyKey: 'issuer'.
	suite destroySecret: 'enrollment'.
	self authorityAgain checkStanding.
	self expect: 1; expect: 2.
	self assert: (self enrollInBand: 1) trust credential lineage equals: 2.
	self assert: (self enrollInBand: 2) trust credential lineage equals: 2.
	self checkEveryPair ] ensure: [
		names do: [ :each | suite destroyKey: each ].
		secrets do: [ :each | suite destroySecret: each ] ]
]

{ #category : #helpers }
TesseraTrustSetupTest >> whyNoFence [
	^ [ self fence. nil ] on: TesseraAuthorityRefused do: [ :e | e return: e messageText ]
]

{ #category : #tests }
TesseraTrustSetupTest >> testTheNextKeyPairOutlivesAStart [
	"The authority's machine changed its key once in lineage 1 (rotate:, §6.5.3), so that its first pair is retired, and destroyed by its name at every start. The pair that it makes for lineage 2 has another name, and the fence finds it, each step here being a process of its own."
	| ring served order |
	ring := Set with: 'root'.
	suite := TesseraKeyRingSuite over: ring.
	self beginAuthority.
	self enroll: 1.
	served := self authorityAgain.
	order := served issuer order: 'authority' utf8Encoded caller: 'ops' utf8Encoded key: #[1].
	served turn.
	self assert: served keyWords equals: 'this machine''s key was changed on the order ' , (TesseraTce hexOf: order).
	self assert: { ring includes: 'authority'. ring includes: 'authority.2' } equals: { false. true }.
	self reserveNext.
	self beginNextIssuer.
	self assert: self whyNoFence isNil description: 'refused: ' , self whyNoFence printString , '; the pairs here: ' , ring asArray printString
]

{ #category : #tests }
TesseraTrustSetupTest >> testAnotherReservationHasAKeyPairOfItsOwn [
	"The same where the reservation is replaced by another before the fence."
	| ring var served |
	ring := Set with: 'root'.
	suite := TesseraKeyRingSuite over: ring.
	self beginAuthority.
	self enroll: 1.
	served := self authorityAgain.
	served issuer order: 'authority' utf8Encoded caller: 'ops' utf8Encoded key: #[1].
	served turn.
	self reserveNext.
	self beginNextIssuer.
	served := self restoringAuthority.
	served reserveLineageFor: 1 groups: { { 2. { 'node-8' utf8Encoded }. served lineages usableBackups first first } } caller: 'operator' utf8Encoded key: #[3].
	(self on: authority) makeNextIssuer.
	self carry: 'issuer.l3.req' from: authority to: root.
	(self on: root) certifyIssuer: 'issuer.l3.req'.
	self carry: 'issuer.l3.cert' from: root to: authority.
	(self on: authority) beginNextIssuer: 'issuer.l3.cert'.
	self assert: self whyNoFence isNil description: 'refused: ' , self whyNoFence printString
]

{ #category : #tests }
TesseraTrustSetupTest >> testAStopAtAnyChangeOfMakingTheNextIssuer [
	"testAStopAtAnyChangeOfTheFence begins after makeNextIssuer; here the stops are in it."
	| var stops var done |
	stops := 0.
	done := false.
	[ done ] whileFalse: [
		self setUp.
		self beginAuthority.
		self enroll: 1.
		self reserveNext.
		authority changesLeft: stops.
		done := [ (self on: authority) makeNextIssuer. true ] on: TesseraAuthorityUnavailable, TesseraLogFault, TesseraStoreRefused do: [ :e | e return: false ].
		authority changesLeft: nil.
		self assert: self authorityAgain lineage equals: 1.
		self beginNextIssuer.
		self fence.
		self assert: self authorityAgain credential lineage equals: 2.
		stops := stops + 1 ].
	self assert: stops > 5 description: stops printString
]

{ #category : #tests }
TesseraTrustSetupTest >> testALostTrustOfTheNextLineageStopsTheMachine [
	"node-1 enrolled in lineage 2, and then the directory trust.l2 is gone. The file beside it says that it was begun, so the machine does not start in lineage 1 instead."
	| disk answer |
	self beginAuthority.
	(self on: authority) makeEnrollmentSecret.
	self expect: 1; enrollInBand: 1.
	self reserveNext; beginNextIssuer; fence.
	self expect: 1; enrollInBand: 1.
	disk := nodes first.
	self assert: (TesseraTrustStore newestOn: disk suite: self suite) trust lineage equals: 2.
	#('trust.l2' 'trust.l2/log') do: [ :directory |
		(disk list: directory) do: [ :each | each value ifFalse: [ disk delete: directory , '/' , each key ] ] ].
	answer := [ (TesseraTrustStore newestOn: disk suite: self suite) trust lineage ] on: TesseraLogFault, TesseraTrustRefused do: [ :e | e return: e messageText ].
	self assert: answer isString description: 'the machine starts in lineage ' , answer printString
]

{ #category : #tests }
TesseraTrustSetupTest >> testAMachineCertifiedOutOfBandInTheNextLineage [
	"The three steps of a deployment without an enrollment master secret, after the fence."
	| disk |
	self beginAuthority.
	self enroll: 1.
	self reserveNext; beginNextIssuer; fence.
	disk := nodes first.
	(self on: disk) makeMachine: 'node-1' deployment: 'shop' lineage: 2 issuerMachine: 'authority' root: 'root.pub'.
	self carry: 'node-1.req' from: disk to: authority.
	(self on: authority) admit: 'node-1.req' roles: self roles.
	self carry: 'node-1.cred' from: authority to: disk.
	(self on: disk) install: 'node-1.cred'.
	self assert: (TesseraTrustStore newestOn: disk suite: self suite) trust credential lineage equals: 2
]

{ #category : #tests }
TesseraTrustSetupTest >> testAHomeIsAddedAfterARestoration [
	"The step that began the authority is run again to add homes (deploying.md), with the certificate of its lineage or with the first one."
	| said |
	self beginAuthority.
	self enroll: 1.
	self reserveNext; beginNextIssuer; fence.
	(self on: authority) beginIssuer: 'issuer.l2.cert' voters: 3 leaseMillis: 20000 homes: 2.
	self assert: (self authorityAgain incarnationOf: 2) equals: 1.
	said := [ (self on: authority) beginIssuer: 'issuer.cert' voters: 3 leaseMillis: 20000 homes: 3 ] on: TesseraTrustRefused, TesseraAuthorityRefused do: [ :e | e return: 'refused: ' , e messageText ].
	self deny: (said beginsWith: 'refused') description: said
]

{ #category : #tests }
TesseraTrustSetupTest >> testAStopAfterTheFenceBeforeTheOperatorIsProvisioned [
	"The process ends between the fence and what follows it; the operator's machine gets its files by the steps at the authority's machine."
	self beginAuthority.
	(self on: authority) makeEnrollmentSecret.
	self expect: 1; enrollInBand: 1.
	self reserveNext; beginNextIssuer; fence.
	self assert: (self authorityAgain issuer enrollmentOf: 'node-1' utf8Encoded) isNil.
	self expect: 1.
	self assert: (self enrollInBand: 1) trust credential lineage equals: 2
]

{ #category : #tests }
TesseraTrustSetupTest >> testTheNextIssuerIsMadeAgainAfterAWriteThatFailed [
	"One write of the authority's disk fails with SystemDataError, whichever, the disk is well again, and the operator asks again: the step is refused once and made then, and the process goes on."
	| var count var done ends |
	ends := OrderedCollection new.
	count := 0.
	done := false.
	[ done ] whileFalse: [ | served desk ask first second |
		self setUp.
		authority failingWith: SystemDataError.
		self beginAuthority.
		self enroll: 1.
		self reserveNext.
		served := self restoringAuthority.
		desk := TesseraRestorationDesk authority: served setup: (self on: authority) provisioning: [ :machine :roles | self fail: 'no machine is provisioned here' ].
		ask := [ [ desk answer: { #makeIssuer. nil. #[7] } on: (TesseraStatedChannel callerNamed: 'operator'). 'made' ]
			on: Error
			do: [ :e | e return: (e class == TesseraAuthorityRefused ifTrue: [ 'refused' ] ifFalse: [ e class name , ': ' , (e messageText ifNil: [ '' ]) ]) ] ].
		authority changesLeft: count.
		first := ask value.
		authority changesLeft: nil.
		second := ask value.
		done := first = 'made'.
		second = 'made' ifFalse: [ ends add: { count. first. second } ].
		count := count + 1 ].
	self assert: ends isEmpty description: ends size printString , ' of ' , count printString , ' changes; the first: ' , (ends isEmpty ifTrue: [ '' ] ifFalse: [ ends first printString ])
]

{ #category : #helpers }
TesseraTrustSetupTest >> fenceStoppedFrom: aStart [
	"The fence as the desk carries it out, node-1 being the operator's machine. The process ends before any change of the disk that the fence or the provisioning after it makes. The next start serves one lineage, and the operator's machine enrolls in the one that began, by the steps at the authority's machine."
	| var stops var done |
	stops := aStart.
	done := false.
	[ done ] whileFalse: [ | served desk |
		self setUp.
		self beginAuthority.
		(self on: authority) makeEnrollmentSecret.
		self expect: 1; enrollInBand: 1.
		self reserveNext; beginNextIssuer.
		served := self restoringAuthority.
		desk := TesseraRestorationDesk
			authority: served
			setup: (self on: authority)
			provisioning: [ :machine :roles | (self on: authority) handOver: machine utf8Decoded number: (served expect: machine roles: roles) by: served ].
		authority changesLeft: stops.
		done := [ | answer |
			answer := TesseraAuthorityWire answerFrom: (desk answer: { #fence. { 1. 2 }. #[2] } on: (TesseraStatedChannel new setMachine: 'node-1' utf8Encoded role: (TesseraTrustRecords caller: 'operator' utf8Encoded))).
			((answer at: 3) at: 2) utf8Decoded beginsWith: 'provisioned node-1' ] on: Error do: [ :e | e return: false ].
		authority changesLeft: nil.
		self authorityAgain lineage = 1 ifTrue: [ self fence ].
		self assert: self authorityAgain credential lineage equals: 2.
		self expect: 1.
		self assert: (self enrollInBand: 1) trust credential lineage equals: 2.
		stops := stops + 5 ].
	self assert: stops > 8 description: stops printString
]

{ #category : #tests }
TesseraTrustSetupTest >> testAStopInTheFenceAndTheOperatorsProvisioning1 [
	self fenceStoppedFrom: 0
]

{ #category : #tests }
TesseraTrustSetupTest >> testAStopInTheFenceAndTheOperatorsProvisioning2 [
	self fenceStoppedFrom: 1
]

{ #category : #tests }
TesseraTrustSetupTest >> testAStopInTheFenceAndTheOperatorsProvisioning3 [
	self fenceStoppedFrom: 2
]

{ #category : #tests }
TesseraTrustSetupTest >> testAStopInTheFenceAndTheOperatorsProvisioning4 [
	self fenceStoppedFrom: 3
]

{ #category : #tests }
TesseraTrustSetupTest >> testAStopInTheFenceAndTheOperatorsProvisioning5 [
	self fenceStoppedFrom: 4
]

{ #category : #restoring }
TesseraTrustSetupTest >> deskOf: anAuthority [
	"The steps of a restoration in the process of anAuthority, node-1 being the machine that asks."
	^ TesseraRestorationDesk
		authority: anAuthority
		setup: (self on: authority)
		provisioning: [ :machine :roles | (self on: authority) handOver: machine utf8Decoded number: (anAuthority expect: machine roles: roles) by: anAuthority ]
]

{ #category : #tests }
TesseraTrustSetupTest >> testAFailureOfTheJournalIsNoRefusal [
	"One write of the authority's disk fails, whichever, while the next issuer begins or the lineage is fenced. Where it was the journal's, no answer goes out as if the process could go on: the step signals what ends it. A failure of another file is told to the operator."
	#(#beginIssuer #fence) do: [ :step | | var count var done var refused var ended |
		count := 0.
		done := false.
		refused := 0.
		ended := 0.
		[ done ] whileFalse: [ | served said |
			self setUp.
			authority failingWith: SystemDataError.
			self beginAuthority.
			(self on: authority) makeEnrollmentSecret.
			self expect: 1; enrollInBand: 1.
			self reserveNext.
			(self on: authority) makeNextIssuer.
			self carry: 'issuer.l2.req' from: authority to: root.
			(self on: root) certifyIssuer: 'issuer.l2.req'.
			self carry: 'issuer.l2.cert' from: root to: authority.
			step == #fence ifTrue: [ (self on: authority) beginNextIssuer: 'issuer.l2.cert' ].
			served := self restoringAuthority.
			authority changesLeft: count.
			said := [ | answer |
				answer := TesseraAuthorityWire answerFrom: ((self deskOf: served)
					answer: { step. (step == #fence ifTrue: [ { 1. 2 } ] ifFalse: [ nil ]). #[2] }
					on: (TesseraStatedChannel new setMachine: 'node-1' utf8Encoded role: (TesseraTrustRecords caller: 'operator' utf8Encoded))).
				step == #fence ifTrue: [ ((answer at: 3) at: 2) utf8Decoded ] ifFalse: [ 'begun' ] ]
					on: Error
					do: [ :e | e return: e class name ].
			authority changesLeft: nil.
			done := said = 'begun' or: [ said beginsWith: 'provisioned node-1' ].
			served journal store isStopped
				ifTrue: [
					ended := ended + 1.
					self assert: (#('TesseraLogFault' 'SystemDataError') includes: said asString) description: step , ' ' , count printString , ': ' , said ]
				ifFalse: [ done ifFalse: [ refused := refused + 1 ] ].
			count := count + 1 ].
		self assert: ended > 0.
		step == #fence ifTrue: [ self assert: refused > 0 ] ]
]

{ #category : #tests }
TesseraTrustSetupTest >> testADamagedTrustOfTheNextLineageIsToldToTheOperator [
	"What this machine keeps of the lineage to come is damaged before the fence: the step is refused with the reason, and the process goes on serving the present lineage."
	| served path said |
	self beginAuthority.
	self enroll: 1.
	self reserveNext.
	(self on: authority) makeNextIssuer.
	path := 'trust.l2/log/' , (authority list: 'trust.l2/log') first key.
	authority damage: path at: 40.
	served := self restoringAuthority.
	said := [ (self deskOf: served) answer: { #makeIssuer. nil. #[2] } on: (TesseraStatedChannel callerNamed: 'operator'). 'made' ]
		on: TesseraAuthorityRefused
		do: [ :e | e return: e messageText ].
	self assert: (said beginsWith: 'the files of the next issuer: ') description: said.
	self assert: { served isStopped. served lineage } equals: { false. 1 }
]

{ #category : #tests }
TesseraTrustSetupTest >> testTheOperatorStatesHowLongOldDataAreKept [
	"Finding 53 (T109): at the authority's machine, whose process does not run, as the session rate. The authority that starts there next keeps it; until it is stated, a backup that needs the old data holds them."
	| said |
	self beginAuthority.
	self assert: self authorityAgain oldDataKept equals: #whileABackupNeedsThem.
	said := (self on: authority) keepOldData: #untilSettled.
	self assert: said equals: 'old data are kept until what they show is settled, and no backup is waited for'.
	self assert: self authorityAgain oldDataKept equals: #untilSettled.
	self should: [ (self on: authority) keepOldData: #aWeek ] raise: TesseraAuthorityRefused.
	self assert: self authorityAgain oldDataKept equals: #untilSettled.
	self assert: ((self on: authority) keepOldData: #whileABackupNeedsThem) equals: 'old data are kept while a backup needs them'.
	self assert: self authorityAgain oldDataKept equals: #whileABackupNeedsThem
]

{ #category : #tests }
TesseraTrustSetupTest >> testAPolicyBeforeTheGenesisIsRefused [
	"Stated where no authority was begun yet: refused, and nothing is left behind that would stand in the way of the beginning."
	| said |
	said := [ (self on: authority) keepOldData: #untilSettled. 'taken' ] on: Error do: [ :e | e return: e class name asString ].
	self assert: said equals: 'TesseraAuthorityRefused'.
	self beginAuthority.
	self assert: self authorityAgain oldDataKept equals: #whileABackupNeedsThem
]
