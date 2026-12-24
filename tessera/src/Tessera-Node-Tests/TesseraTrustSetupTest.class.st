"The steps by which an operator gives a deployment its keys and credentials out of band (TesseraTrustSetup; TESSERA §7.1, §6.5.3; TM7's slice 7e), each machine a disk of its own and the operator carrying the files: afterwards every machine judges every other's credential; a step run again changes nothing; a step that stopped before any change of the disk is completed by running it again, and one machine gets one credential; a damaged, foreign or exchanged file is refused; and the authority that starts again signs its statements under the machine's credential. One case runs with TS-1's true keys."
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

{ #category : #tests }
TesseraTrustSetupTest >> testAStepThatStoppedIsCompleted [
	"The authority's process stops before its first change of the disk, its second and so on, and the operator runs the steps again from the first."
	| var count var stopped |
	count := 0.
	stopped := true.
	[ stopped ] whileTrue: [
		| facts |
		self setUp.
		authority changesLeft: count.
		stopped := [ self beginAuthority. self enroll: 1. false ] on: TesseraAuthorityUnavailable do: [ :e | e return: true ].
		authority changesLeft: nil.
		self beginAuthority.
		self enroll: 1; enroll: 2.
		self checkEveryPair.
		facts := self authorityAgain.
		#('authority' 'node-1' 'node-2') do: [ :each | self assert: (facts issuer standingOf: each utf8Encoded) size equals: 1 ].
		self assert: facts issuer contestedMachines isEmpty.
		count := count + 1 ].
	self assert: count > 15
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
	"The trust of the machine of aDisk, as its next process starts with it."
	^ (TesseraTrustStore on: (TesseraTrustJournal onDisk: aDisk) suite: self suite) trust
]
