"The ground the tests of a restored group stand on (TESSERA §6.4.3, §6.4.4; TM9's slice 9d), abstract. world is the group of the lineage in force (worlds holds those before it too): the first one's until restore is told, and then the next one's, begun from the backup, on machines of its own and over the same authority. All of them run side by side (runFor:), five simulated seconds at a time, and meet only at the authority; inOld: asks the one before. The leases last ten minutes in place of the profile's hour (T39: a scaled lease, which the run reports), so that a restoration waits for a little more than ten minutes of the authority's clock, and Raft's times are a hundredfold, as in TesseraLeaseTest."
Class {
	#name : #TesseraRestorationCase,
	#superclass : #TesseraGroupCase,
	#instVars : [ 'worlds', 'configurations', 'targets', 'backup', 'lineage', 'reconciliation', 'installed', 'origins', 'acts', 'keepings' ],
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #running }
TesseraRestorationCase >> authorityArguments [
	^ { 'tessera-group' utf8Encoded. 600000000 } asReadOnlyCopy
]

{ #category : #running }
TesseraRestorationCase >> authorityTiming [
	^ #(1 10 2 10)
]

{ #category : #running }
TesseraRestorationCase >> electionTicks [
	^ 60000
]

{ #category : #running }
TesseraRestorationCase >> openTicks [
	^ 20000
]

{ #category : #running }
TesseraRestorationCase >> timing [
	^ #(15000 30000 5000 64)
]

{ #category : #running }
TesseraRestorationCase >> historyLines [
	"The runs of all lineages as one history, in the format's version 13, once there are two (TesseraHistoryWriter linesFor:acts:)."
	| writer |
	(worlds isNil or: [ worlds size = 1 ]) ifTrue: [ ^ super historyLines ].
	writer := TesseraHistoryWriter new.
	writer recipient: (worlds first request: #recipientMode) observation value.
	^ (writer linesFor: ((1 to: worlds size) collect: [ :i | | one |
		one := worlds at: i.
		{ i.
		(one request: #history) observation value.
		(one request: #log) observation value.
		self entries: (one request: #committedLog) observation value of: i.
		(one request: #homeConfigurations) observation value.
		3.
		origins at: i } ]) acts: acts asArray) asReadOnlyCopy
]

{ #category : #running }
TesseraRestorationCase >> entries: someEntries of: aGroup [
	"The group's committed log: what a machine of it ever knew to be committed (TesseraWorld committedLog), and after that what the reconciliation of its voters shows, which may be more: a majority accepted an entry, and its leader stopped before it heard so."
	| last through |
	reconciliation isNil ifTrue: [ ^ someEntries ].
	reconciliation recovered description group = aGroup ifFalse: [ ^ someEntries ].
	last := someEntries isEmpty ifTrue: [ 0 ] ifFalse: [ someEntries last index ].
	through := reconciliation recovered description position first.
	^ someEntries asArray , ((last + 1 to: through) collect: [ :i | reconciliation verdicts committedEntryAt: i ]) asArray
]

{ #category : #running }
TesseraRestorationCase >> prepare: anAuthority [
	lineage := 1.
	acts := OrderedCollection new.
	(anAuthority request: #restores: with: true) observation value.
	(anAuthority request: #restoredBy:bodiesGivenUpBy: withArguments: { #('operator'). #() } asReadOnlyCopy) observation value.
	^ anAuthority
]

{ #category : #running }
TesseraRestorationCase >> configure: aConfiguration [
	^ aConfiguration inLineage: lineage incarnation: (self tell: #incarnationOf: with: { aConfiguration home })
]

{ #category : #running }
TesseraRestorationCase >> homeCount [
	"How many homes the group has, home 1 the case's; a subclass says more."
	^ 1
]

{ #category : #running }
TesseraRestorationCase >> setUp [
	super setUp.
	worlds := OrderedCollection with: world.
	configurations := OrderedCollection with: configuration.
	origins := OrderedCollection with: nil.
	targets := OrderedCollection with: target.
	self homeCount - 1 timesRepeat: [ | further |
		further := self newHomeConfiguration.
		targets add: (RemoteStandIn for: (Smalltalk at: self rootClass) oid: (self openHome: further) oid timeline: 1).
		configurations add: further ]
]

{ #category : #running }
TesseraRestorationCase >> tearDown [
	"The oracle of the leases for the lineages before too."
	| found |
	found := (worlds isNil ifTrue: [ #() ] ifFalse: [ worlds asArray allButLast: 1 ]) inject: #() into: [ :all :each | all , (each request: #fenceViolations) observation value ].
	super tearDown.
	self assert: found isEmpty description: 'the oracle found fence violations in an old lineage: ' , found printString
]

{ #category : #running }
TesseraRestorationCase >> prepareWorld [
	"The voters name their storages, so that their logs can be kept after the fence."
	super prepareWorld.
	(world request: #useStorages: with: (self shared: ((1 to: 3) collect: [ :each | self storageOf: each ]))) observation value
]

{ #category : #helpers }
TesseraRestorationCase >> tell: aSelector with: someArguments [
	| answer |
	answer := (authority request: aSelector withArguments: (self shared: someArguments)) observation value.
	aSelector = #fenceLineage:caller:key: ifTrue: [ | fence |
		fence := (TesseraStatement fromSigned: answer) body first last.
		acts add: { self now. #fenced. fence first. fence last. fence first + 1 } ].
	aSelector = #declareBaselineOf:accepting:caller:key: ifTrue: [ acts add: { self now. #inService. someArguments first } ].
	^ answer
]

{ #category : #helpers }
TesseraRestorationCase >> shared: aStructure [
	"aStructure read-only at every level, as it has to be to cross to an actor."
	^ aStructure isArray ifTrue: [ (aStructure collect: [ :each | self shared: each ]) asArray asReadOnlyCopy ] ifFalse: [ aStructure ]
]

{ #category : #helpers }
TesseraRestorationCase >> minutes: aCount [
	^ aCount * 60000
]

{ #category : #helpers }
TesseraRestorationCase >> runFor: someTicks [
	"Every lineage's group, once there are several."
	| var left present |
	(worlds isNil or: [ worlds size = 1 ]) ifTrue: [ ^ super runFor: someTicks ].
	present := world.
	left := someTicks.
	[ [ left > 0 ] whileTrue: [ | step |
		step := left min: 5000.
		worlds do: [ :each |
			world := each.
			super runFor: step ].
		left := left - step ] ] ensure: [ world := present ]
]

{ #category : #helpers }
TesseraRestorationCase >> inOld: aBlock [
	"Evaluate aBlock with the group of the lineage before as the case's world."
	| present |
	present := world.
	world := worlds at: worlds size - 1.
	^ [ aBlock value ] ensure: [ world := present ]
]

{ #category : #helpers }
TesseraRestorationCase >> machine: aNumber [
	"The machine of voter aNumber of the present lineage."
	^ (lineage = 1 ifTrue: [ 'node-' ] ifFalse: [ 'r' , lineage printString , '-' ]) utf8Encoded , aNumber printString utf8Encoded
]

{ #category : #helpers }
TesseraRestorationCase >> storageOf: aNumber [
	^ ByteArray withAll: ((1 to: 16) collect: [ :i | lineage * 16 + aNumber ]) asArray
]

{ #category : #helpers }
TesseraRestorationCase >> credentialOf: aNumber [
	^ TesseraOpenSuite open
		signRecord: (TesseraTrustRecords machineCredentialSuite: 0 deployment: 'tessera-group' utf8Encoded lineage: lineage epoch: 1 machine: (self machine: aNumber) roles: { TesseraTrustRecords replicaOfGroup: lineage } publicKey: (self machine: aNumber))
		key: TesseraTrustSuite issuerKeyName
]

{ #category : #helpers }
TesseraRestorationCase >> backUp [
	"A checkpoint, then a backup by the leader's machine, registered with the authority."
	| node credential |
	node := self leader.
	configurations do: [ :each | (world request: #checkpoint:home:at: withArguments: { node. each home. self now } asReadOnlyCopy) observation value ].
	self runFor: 20000.
	backup := (world request: #backupFrom: with: node) observation value.
	credential := self credentialOf: node.
	self
		assert: (self tell: #registerBackup:statement:credential: with: {
			backup description bytes.
			backup description wordBy: (TesseraCredential fromSigned: credential) key: 'its' epoch: lineage suite: TesseraOpenSuite open.
			credential })
		equals: backup description digest
]

{ #category : #helpers }
TesseraRestorationCase >> fenceOld [
	"Steps 1 and 2 of §6.4.3: the next lineage reserved, with the backup its one group begins from, and the present one fenced. What became of its voters is said apart (sayKept:)."
	| next |
	next := lineage + 1.
	lineage := next.
	self tell: #reserveLineageFor:groups:caller:key: with: { next - 1. { { next. (1 to: 3) collect: [ :each | self machine: each ]. backup description digest } }. 'operator' utf8Encoded. { 1. next } }.
	self tell: #fenceLineage:caller:key: with: { next - 1. 'operator' utf8Encoded. { 2. next } }.
	self tell: #ensureGenesisHomes: with: { configurations size }
]

{ #category : #helpers }
TesseraRestorationCase >> beginNew [
	"Step 3: the backup confirmed to a storage of each new machine, and installed there. The group starts, and waits until no lease of the old lineage can be in force."
	| begun |
	configurations := configurations collect: [ :each | self configurationOf: each home ].
	origins add: { backup description group. backup description position. (backup description homes collect: [ :each | each first ]) asArray }.
	configuration := configurations first.
	1 to: 3 do: [ :each | self tell: #confirmBackupTo:in:storage: with: { self machine: each. lineage. self storageOf: each } ].
	begun := self now.
	world := TesseraWorld spawnSeed: self seed + lineage groups: 1 voters: 3 timing: self timing delays: self delays.
	worlds add: world.
	(world request: #useAuthority:seed:timing: withArguments: (self shared: { authority. self seed + lineage. self authorityTiming })) observation value.
	self prepareWorld.
	(world request: #restore:homes:storages:at:quota: withArguments: (self shared: { backup. configurations asArray. (1 to: 3) collect: [ :each | self storageOf: each ]. begun. self storeQuota })) observation value
]

{ #category : #helpers }
TesseraRestorationCase >> groupName [
	"The present lineage's group, by the name of its log."
	^ lineage = 1 ifTrue: [ 'group-sim' utf8Encoded ] ifFalse: [ ('group-sim-l' , lineage printString) utf8Encoded ]
]

{ #category : #helpers }
TesseraRestorationCase >> configurationOf: aHome [
	"The configuration of a home that the authority knows, in the present lineage."
	| facts |
	facts := self tell: #factsOfHome: with: { aHome }.
	^ self configure: (TesseraHomeConfiguration
		home: aHome
		timeline: (facts at: 2)
		group: self groupName
		root: self rootClass
		classes: self classNames
		serials: (facts at: 4)
		effects: (facts at: 5)
		manifest: (TesseraSha384 digestOf: facts first)
		credential: (facts at: 6)
		floor: (facts at: 7))
]

{ #category : #helpers }
TesseraRestorationCase >> activate [
	"Wait until the new group has leases, a leader and its fences, and then declare the baseline."
	self runFor: (self minutes: 12).
	self declareBaseline.
	self runFor: 20000
]

{ #category : #helpers }
TesseraRestorationCase >> restore [
	"The present lineage fenced, and the next one begun from the last backup."
	self fenceOld.
	self sayKept: #().
	self beginNew
]

{ #category : #helpers }
TesseraRestorationCase >> sayKept: someNodes [
	"The operator says of the voters of the lineage before which are kept, as copies; without a word about each no new machine begins."
	| old |
	lineage := lineage - 1.
	old := (1 to: 3) collect: [ :each | self machine: each ].
	lineage := lineage + 1.
	keepings := (keepings ifNil: [ 0 ]) + 1.
	1 to: 3 do: [ :each | | isKept |
		isKept := someNodes includes: each.
		self tell: #keep:of:in:as:digest:caller:key: with: { old at: each. lineage - 1. lineage - 1. isKept ifTrue: [ 2 ] ifFalse: [ 0 ]. isKept ifTrue: [ TesseraSha384 digestOf: (old at: each) ] ifFalse: [ nil ]. 'operator' utf8Encoded. { 5. keepings. each } } ]
]

{ #category : #helpers }
TesseraRestorationCase >> declareBaseline [
	"Step 6, at the authority: the lineage is in service from now on. Its homes learn it from their machines."
	self tell: #declareBaselineOf:accepting:caller:key: with: { lineage. #(). 'operator' utf8Encoded. { 3. lineage } }
]

{ #category : #helpers }
TesseraRestorationCase >> refusalOf: aBlock [
	^ [ aBlock value. nil ] on: TesseraAuthorityRefused do: [ :e | e return: e messageText ]
]

{ #category : #helpers }
TesseraRestorationCase >> replenish: aCount token: aToken as: aSession [
	"At the leader of the case's world."
	^ self submit: (self attempt: #replenish: with: { aCount } token: aToken session: aSession attempt: 1) at: self leader
]

{ #category : #helpers }
TesseraRestorationCase >> lookUp: aToken as: aSession [
	^ self lookUp: (self attempt: #replenish: with: #(5) token: aToken session: aSession attempt: 1) at: self leader
]

{ #category : #helpers }
TesseraRestorationCase >> sessionOf: aName [
	^ TesseraSession issuedBy: authority to: aName utf8Encoded
]

{ #category : #helpers }
TesseraRestorationCase >> controlKinds [
	"The record kinds of the committed fence, reconciliation and baseline entries (106 to 108), in log order."
	^ (((self ask: #committedLog) collect: [ :each | (TesseraTce decode: each payload) first ]) select: [ :each | each between: 106 and: 108 ]) asArray
]

{ #category : #helpers }
TesseraRestorationCase >> assertReplicasAgree [
	| digests |
	digests := self digests.
	self assert: digests size equals: 3.
	self assert: (digests allSatisfy: [ :each | each = digests first ]) description: 'the replicas differ'
]

{ #category : #helpers }
TesseraRestorationCase >> commitTimes [
	"The times at which a voter of the case's world noted that its commit index advanced, ascending."
	^ (((self ask: #log) select: [ :each | each size = 4 and: [ (each at: 3) = #committed ] ]) collect: [ :each | each first ]) asArray
]

{ #category : #helpers }
TesseraRestorationCase >> verdictOn: aToken as: aSession [
	"What the voters of the lineage before show about a key, all three read (§6.4.4; TesseraVerdicts)."
	^ self inOld: [ (TesseraVerdicts of: (self ask: #retainedVoters) mechanism: 3)
		verdictOnKey: (TesseraTce decode: (self attempt: #replenish: with: #(5) token: aToken session: aSession attempt: 1) key) ]
]

{ #category : #helpers }
TesseraRestorationCase >> holdNextRequest: aKind for: someTicks [
	"The next request that the leader of the case's world appends meets a hold at both followers (TesseraWorld fireHoldFor:payload:at:)."
	self fault: { #holdOnProposal. 64. aKind. someTicks } asReadOnlyCopy.
	self runFor: 1
]

{ #category : #helpers }
TesseraRestorationCase >> deliver: aSelector with: someArguments token: aToken as: aSession home: anIndex at: aNode [
	"A request to the anIndex-th home, handed to voter aNode; the response that comes back within five seconds, or nil."
	| replies |
	replies := SharedQueue new: 4.
	(world request: #invoke:operation:node:home:at:replyTo: withArguments: { Tessera attemptOn: (targets at: anIndex) requestId: (aSession requestId: aToken) send: aSelector withArguments: someArguments attempt: 1. #submit:. aNode. (configurations at: anIndex) home. self now. replies reference } asReadOnlyCopy) observation value.
	self runFor: 5000.
	^ self responseOn: replies
]

{ #category : #helpers }
TesseraRestorationCase >> recoverReading: someNodes [
	"Step 5 of §6.4.3, once lineage is the new one (fenceOld): wait until no lease of the old lineage can be in force, read those voters of it that are left, and have the new group begin from what they show together with the backup (TesseraReconciliation)."
	| voters digest |
	self runFor: (self minutes: 12).
	self tell: #advanceTo: with: { self now * 1000 }.
	self sayKept: someNodes.
	voters := (self ask: #retainedVoters) collect: [ :each | (someNodes includes: each node) ifTrue: [ each ] ifFalse: [ TesseraRetainedVoter node: each node unread: #notRetained ] ].
	reconciliation := TesseraReconciliation of: backup verdicts: (TesseraVerdicts of: voters mechanism: 3 beganAt: ((origins at: lineage - 1) ifNil: [ 0 ] ifNotNil: [ :origin | (origin at: 2) first ])) lineage: lineage - 1 group: lineage - 1 configurations: configurations.
	backup := reconciliation recovered.
	someNodes isEmpty ifTrue: [ ^ self ].
	digest := self tell: #recoverGroup:in:from:reading:as:caller:key: with: { lineage. lineage. backup description bytes. lineage - 1. TesseraLineages digestOfRows: ((((self tell: #standingOfLineages with: #()) at: 10) detect: [ :each | each first = (lineage - 1) ]) at: 2). 'operator' utf8Encoded. { 4. lineage } }.
	self assert: digest equals: backup description digest
]

{ #category : #helpers }
TesseraRestorationCase >> restoreReading: someNodes [
	"restore, with what those old voters show."
	self fenceOld.
	self recoverReading: someNodes.
	self beginNew
]

{ #category : #helpers }
TesseraRestorationCase >> reportOn: aHome [
	"What the reconciliation settles about aHome, as its leader commits it (TesseraHome reconcileBy:). installed is the backup that the group began with, where that is not what the reconciliation recovered."
	| fences |
	fences := (TesseraStatement fromSigned: (self tell: #fenceStatement with: #())) body first.
	^ self shared: (reconciliation
		reportOn: aHome
		issuedIn: lineage - 1
		from: (fences size = 1 ifTrue: [ 1 ] ifFalse: [ (fences at: fences size - 1) last + 1 ])
		through: fences last last
		evidence: (TesseraSha384 digestOf: 'the old voters'' directories' utf8Encoded)
		since: installed)
]

{ #category : #helpers }
TesseraRestorationCase >> readLater: someNodes [
	"The group has gone on from the backup that it began with, and then those old voters are found (T93)."
	| voters |
	installed := backup.
	self sayKept: someNodes.
	voters := (self inOld: [ self ask: #retainedVoters ]) collect: [ :each | (someNodes includes: each node) ifTrue: [ each ] ifFalse: [ TesseraRetainedVoter node: each node unread: #notRetained ] ].
	reconciliation := TesseraReconciliation of: backup verdicts: (TesseraVerdicts of: voters mechanism: 3 beganAt: ((origins at: lineage - 1) ifNil: [ 0 ] ifNotNil: [ :origin | (origin at: 2) first ])) lineage: lineage - 1 group: lineage - 1 configurations: configurations
]

{ #category : #helpers }
TesseraRestorationCase >> reconcile [
	"Hand each home what the reconciliation settles about it."
	configurations do: [ :each | (world request: #reconcile:by: withArguments: { each home. self reportOn: each home } asReadOnlyCopy) observation value ].
	self runFor: 10000
]
