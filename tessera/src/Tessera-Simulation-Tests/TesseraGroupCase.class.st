"The ground the tests of a home on a simulated group of three stand on (TesseraWorld; the TESSERA session's TM2 design), abstract: setUp creates an identity authority, a home's configuration (its root class rootClass, its classes classNames), a world of groupCount groups of three voters on three machines (seed; one group, unless a subclass hosts more, TM5's slice 5c), runs it until its groups have leaders, opens the home in the first group and keeps the root's reference, a stand-in of it (target) and two callers' sessions (alice, bob). The helpers deliver a request through the world and run it for a while (request:operation:at:, submit:at:, queryAt:selector:with:), read the voters (leader, the first group's; leaderOfGroup:; now), make further homes (newHomeConfiguration, newHomeConfigurationInGroup:, openHome:), and ask the replicas (homeOf:, digests, outboxAt:) while no run is under way; historyLines is the run as the checker's history. They also give stand-ins of OIDs of the case's home, B, under which nothing is published (unpublishedOfB:, the top of its leader's latest allocation block), and check a key's Rejected(NotYetPublished) naming one of them (assertNotYetPublished:oid:), for the cases of a staging home that awaits B. My subclasses hold the tests."
Class {
	#name : #TesseraGroupCase,
	#superclass : #TestCase,
	#instVars : [ 'authority', 'configuration', 'world', 'root', 'target', 'alice', 'bob' ],
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #helpers }
TesseraGroupCase >> arm: aName at: aNode [
	^ (world request: #arm:node:at: withArguments: { aName. aNode. self now } asReadOnlyCopy) observation value
]

{ #category : #helpers }
TesseraGroupCase >> ask: aSelector [
	^ (world request: aSelector) observation value
]

{ #category : #helpers }
TesseraGroupCase >> attempt: aSelector with: someArguments token: aToken session: aSession attempt: anInteger [
	^ Tessera attemptOn: target requestId: (aSession requestId: aToken) send: aSelector withArguments: someArguments attempt: anInteger
]

{ #category : #running }
TesseraGroupCase >> classNames [
	^ #(#TesseraStock)
]

{ #category : #helpers }
TesseraGroupCase >> digests [
	"The state digest of every live replica (asked while no run is under way)."
	^ ((self ask: #roles) collect: [ :each | ((self homeOf: each first) request: #stateDigest) observation value ]) asArray
]

{ #category : #helpers }
TesseraGroupCase >> fault: aFault [
	^ (world request: #fault:at: withArguments: { aFault. self now } asReadOnlyCopy) observation value
]

{ #category : #helpers }
TesseraGroupCase >> historyLines [
	"The run so far, as the checker's history (TesseraWorld historyLines)."
	^ (world request: #historyLines) observation value
]

{ #category : #helpers }
TesseraGroupCase >> homeOf: aNode [
	^ (world request: #homeOf: withArguments: { aNode } asReadOnlyCopy) observation value
]

{ #category : #helpers }
TesseraGroupCase >> isUp: aNode [
	^ (self ask: #roles) anySatisfy: [ :each | each first = aNode ]
]

{ #category : #helpers }
TesseraGroupCase >> leader [
	"The one voter of the first group that leads, the group of the case's home (leaderOfGroup:)."
	^ self leaderOfGroup: 1
]

{ #category : #helpers }
TesseraGroupCase >> lookUp: anAttempt at: aNode [
	^ self request: anAttempt operation: #lookUp: at: aNode
]

{ #category : #helpers }
TesseraGroupCase >> now [
	^ self ask: #now
]

{ #category : #helpers }
TesseraGroupCase >> outboxAt: aNode [
	^ ((self homeOf: aNode) request: #outboxItems) observation value
]

{ #category : #helpers }
TesseraGroupCase >> queryAt: aNode selector: aSelector with: someArguments [
	"A strict query of the root through the group."
	^ self request: (TesseraTce encode: (TesseraRecords queryReceiver: (TesseraQualifiedReference timeline: 1 oid: root oid) operation: (TesseraRecords sendOperation: aSelector) arguments: someArguments declared: #())) operation: #query: at: aNode
]

{ #category : #helpers }
TesseraGroupCase >> request: aRequest operation: aSelector at: aNode [
	"Deliver aRequest to aNode now, run the world for a while, and answer the response the caller received, or nil when none reached it."
	| replies |
	replies := SharedQueue new: 4.
	(world request: #invoke:operation:node:at:replyTo: withArguments: { aRequest. aSelector. aNode. self now. replies reference } asReadOnlyCopy) observation value.
	self runFor: 3000.
	replies size = 0 ifTrue: [ ^ nil ].
	^ replies next
]

{ #category : #running }
TesseraGroupCase >> rootClass [
	^ #TesseraStock
]

{ #category : #helpers }
TesseraGroupCase >> runFor: someTicks [
	| done |
	done := SharedQueue new: 1.
	world send: #runUntil:replyTo: withArguments: { self now + someTicks. done reference } asReadOnlyCopy.
	done next
]

{ #category : #running }
TesseraGroupCase >> seed [
	^ 11
]

{ #category : #running }
TesseraGroupCase >> setUp [
	authority := (Actor spawn: TesseraAuthority with: (ActorSpec build: [ :spec | spec name: 'tessera authority'; arguments: self authorityArguments ])) reference.
	self prepare: authority.
	configuration := self newHomeConfiguration.
	world := TesseraWorld spawnSeed: self seed groups: self groupCount voters: 3 timing: self timing delays: self delays.
	self usesLeases ifTrue: [ (world request: #useAuthority:seed:timing: withArguments: { authority. self seed. self authorityTiming } asReadOnlyCopy) observation value ].
	self prepareWorld.
	(world request: #startWithQuota: with: self storeQuota) observation value.
	self runFor: self electionTicks.
	root := self openHome: configuration.
	target := RemoteStandIn for: (Smalltalk at: self rootClass) oid: root oid timeline: 1.
	alice := TesseraSession issuedBy: authority to: 'alice' utf8Encoded.
	bob := TesseraSession issuedBy: authority to: 'bob' utf8Encoded
]

{ #category : #helpers }
TesseraGroupCase >> submit: anAttempt at: aNode [
	^ self request: anAttempt operation: #submit: at: aNode
]

{ #category : #helpers }
TesseraGroupCase >> deliver: aRequest operation: aSelector at: aNode after: someTicks [
	"Have aRequest delivered to aNode someTicks from now, without running the world; answers the queue its response comes back on (responseOn:)."
	| replies |
	replies := SharedQueue new: 4.
	(world request: #invoke:operation:node:at:replyTo: withArguments: { aRequest. aSelector. aNode. self now + someTicks. replies reference } asReadOnlyCopy) observation value.
	^ replies
]

{ #category : #helpers }
TesseraGroupCase >> responseOn: aQueue [
	"The response that came back on aQueue, or nil when none reached its caller."
	aQueue size = 0 ifTrue: [ ^ nil ].
	^ aQueue next
]

{ #category : #helpers }
TesseraGroupCase >> countOf: aType [
	"How many entries of aType the group's committed log holds."
	^ ((self ask: #committedLog) select: [ :each | each type = aType ]) size
]

{ #category : #running }
TesseraGroupCase >> configure: aConfiguration [
	"The home's configuration as a test wants it: as built by default (a subclass scales what a gate run may scale, and reports it)."
	^ aConfiguration
]

{ #category : #helpers }
TesseraGroupCase >> probe: aBoolean [
	"From now on every replica schedules ticks as if something waited on elapsed time (aBoolean true), or no longer: a run of the ledger alone (TesseraWorld probe:node:at:)."
	#(1 2 3) do: [ :each |
		(world request: #probe:node:at: withArguments: { aBoolean. each. self now } asReadOnlyCopy) observation value ]
]

{ #category : #helpers }
TesseraGroupCase >> timerRate: aRate at: aNode [
	"From now on aNode's timer runs at aRate times simulated time (TesseraWorld timerRate:node:at:)."
	^ (world request: #timerRate:node:at: withArguments: { aRate. aNode. self now } asReadOnlyCopy) observation value
]

{ #category : #helpers }
TesseraGroupCase >> ledgers [
	"{ node. creditedTime. lastTick } of every live replica (TesseraHome ledger; asked while no run is under way)."
	^ ((self ask: #roles) collect: [ :each | { each first } , ((self homeOf: each first) request: #ledger) observation value ]) asArray
]

{ #category : #helpers }
TesseraGroupCase >> ticks [
	"The committed ticks, { index. term. committedPosition. reading } each, in log order (TCK, TesseraHomeEntries)."
	^ ((self ask: #committedLog) select: [ :each | each type = #tick ]) collect: [ :each | | record |
		record := TesseraTce decode: each payload.
		{ each index. each term. record at: 3. record at: 4 } ]
]

{ #category : #helpers }
TesseraGroupCase >> checkpointAt: aNode [
	"Have aNode's home replica, where it leads, commit a checkpoint now (TesseraWorld checkpoint:at:)."
	^ (world request: #checkpoint:at: withArguments: { aNode. self now } asReadOnlyCopy) observation value
]

{ #category : #helpers }
TesseraGroupCase >> inclusions [
	"{ node. inclusion } of every live replica, the inclusion { cut. C. holders } of the qualifying checkpoint it knows, or nil (TesseraHome inclusion)."
	^ ((self ask: #roles) collect: [ :each | { each first. ((self homeOf: each first) request: #inclusion) observation value } ]) asArray
]

{ #category : #helpers }
TesseraGroupCase >> bases [
	"{ node. base. used } of every voter's store: the index its log begins after, once a prefix was compacted (TM4's slice 4b2), and the bytes it holds (TesseraWorld bases)."
	^ self ask: #bases
]

{ #category : #helpers }
TesseraGroupCase >> close: aClose at: aNode [
	"A request to close a session (TesseraSessionClose, §1.5) delivered to aNode: a caller's, or the identity authority's certification relayed (requester nil). Answers the response the caller received, or nil when none reached it."
	^ self request: aClose operation: #closeSession: at: aNode
]

{ #category : #running }
TesseraGroupCase >> storeQuota [
	"The bytes each voter's store may hold: Appendix A's Q, scaled as a gate run may scale it and must report (64 MiB by default; a subclass shrinks it to reach the storage classes' marks, §2.4)."
	^ 64 * 1024 * 1024
]

{ #category : #helpers }
TesseraGroupCase >> storage [
	"{ node. normal. reclamation. readiness. used. quota } of every voter's store: its entries' bytes by storage class, the bytes it holds in all, and its quota (TesseraWorld storage, §2.4)."
	^ self ask: #storage
]

{ #category : #running }
TesseraGroupCase >> usesLeases [
	"Whether the group runs under the leases of fencing mechanism 3, granted by the case's authority (TM4's slice 4f3; TesseraWorld useAuthority:seed:timing:): every group case does, as Phase 0a's gate runs (L2566: mechanism 3 from the lineage's first entry)."
	^ true
]

{ #category : #running }
TesseraGroupCase >> timing [
	"The group's Raft timing { electionMin. electionMax. heartbeat. batch } in ticks: the port's default (TesseraWorld spawnSeed:voters:); the lease cases take it × 100. A fifth element says after how many unanswered heartbeats a leader steps down (TesseraRaftNode quorumRounds)."
	^ #(150 300 50 64)
]

{ #category : #running }
TesseraGroupCase >> patientTiming [
	"timing for a case that needs a leader to stay although no follower answers it for seconds or minutes, because it slows the answers or cuts the leader off: 2,000 unanswered heartbeats, where the port's default is 7 (TM7's slice 7m)."
	^ #(150 300 50 64 2000)
]

{ #category : #running }
TesseraGroupCase >> delays [
	"The network's delays { min. max } between voters, in ticks."
	^ #(1 10)
]

{ #category : #running }
TesseraGroupCase >> authorityArguments [
	"What the case's identity authority begins with: its deployment's name, and the profile's lease unless a subclass scales it (TesseraAuthority class newActorBehaviour:)."
	^ 'tessera-group' utf8Encoded
]

{ #category : #running }
TesseraGroupCase >> authorityTiming [
	"The authority's traffic { delayMin. delayMax. writeTicks. batchTicks } in ticks (TesseraWorldLeases): instant by default, so that the voters hold their leases from their boot's tick and a group's schedule is the one it had without leases."
	^ #(0 0 0 0)
]

{ #category : #running }
TesseraGroupCase >> electionTicks [
	"How long setUp runs the group before it opens the home: long enough for a leader."
	^ 2000
]

{ #category : #running }
TesseraGroupCase >> openTicks [
	"How long setUp runs the group while the home opens."
	^ 1000
]

{ #category : #running }
TesseraGroupCase >> tearDown [
	"Every group case runs under the oracle of fencing mechanism 3 (TM4's slice 4f3; L2566, L2723, L2730, L1695): no validation outside a committed grant's guard, none under a lease of an earlier incarnation, no grant added to a transition after its proposal, no report beyond what was validated. A case that provokes violations takes them first (takeFenceViolations)."
	| found |
	found := world isNil
		ifTrue: [ #() ]
		ifFalse: [ [ self ask: #fenceViolations ] on: Error do: [ :e | e return: #() ] ].
	super tearDown.
	self assert: found isEmpty description: 'the oracle found fence violations: ' , found printString
]

{ #category : #running }
TesseraGroupCase >> prepare: anAuthority [
	"The case's identity authority before it reserves the home's ranges: as it starts (a subclass may shrink its ranges, rangeSizes:, as a gate run may, and report them)."
	^ anAuthority
]

{ #category : #helpers }
TesseraGroupCase >> historyLinesOfVersion: anInteger [
	"The run so far, as the checker's history in the format's version anInteger (TesseraWorld historyLinesOfVersion:)."
	^ (world request: #historyLinesOfVersion: with: anInteger) observation value
]

{ #category : #helpers }
TesseraGroupCase >> newHomeConfiguration [
	"A further home of the case's deployment in the world's first group (newHomeConfigurationInGroup:)."
	^ self newHomeConfigurationInGroup: 'group-sim' utf8Encoded
]

{ #category : #helpers }
TesseraGroupCase >> openHome: aConfiguration [
	"Have the world open aConfiguration's home in its group — recorded in its directory, a replica on every voter that is up, its creation committed by the leader's replica (TesseraWorld openHome:replyTo:) — and run for openTicks; answers the root's reference, or the world's refusal (#alreadyOpen, #otherGroup, #refused, #noLeader)."
	| opened |
	opened := SharedQueue new: 4.
	world send: #openHome:replyTo: withArguments: { aConfiguration. opened reference } asReadOnlyCopy.
	self runFor: self openTicks.
	^ opened next
]

{ #category : #running }
TesseraGroupCase >> groupCount [
	"How many groups the world hosts on its three machines (TesseraWorld spawnSeed:groups:voters:timing:delays:; TM5's slice 5c, T50): one, as P0-default-24 has; a case that needs another group's homes says more."
	^ 1
]

{ #category : #helpers }
TesseraGroupCase >> leaderOfGroup: aGroupNumber [
	"The one voter of group aGroupNumber that leads; the test fails if there is none or more than one."
	| leaders |
	leaders := (world request: #leadersOfGroup: with: aGroupNumber) observation value.
	self assert: leaders size equals: 1.
	^ leaders first first
]

{ #category : #helpers }
TesseraGroupCase >> newHomeConfigurationInGroup: aGroupName [
	"A further home of the case's deployment, as a home's creation begins (§1.1.2; TM5's slice 5a3): the identity authority issues its ID (createHome, AHOM) and its first reservations, and its configuration is made from the authority's facts of it (TesseraAuthority factsOfHome:), as a node makes one (TesseraNodeMain configurationFromFacts:root:classes:), in the group named aGroupName (the world's groupNames; TM5's slice 5c), of the case's root class, through configure:. openHome: then has the world record it in its directory and open it in that group."
	| homeId facts |
	homeId := (authority request: #createHome) observation value.
	(authority request: #reserveOidsFor:incarnation: with: homeId with: 1) observation value.
	(authority request: #reserveEffectIdsFor:incarnation: with: homeId with: 1) observation value.
	facts := (authority request: #factsOfHome: with: homeId) observation value.
	^ self configure: (TesseraHomeConfiguration
		home: (facts at: 3)
		timeline: (facts at: 2)
		group: aGroupName
		root: self rootClass
		classes: self classNames
		serials: (facts at: 4)
		effects: (facts at: 5)
		manifest: (TesseraSha384 digestOf: facts first)
		credential: (facts at: 6)
		floor: (facts at: 7))
]

{ #category : #helpers }
TesseraGroupCase >> unusedOidOf: aHome [
	"An OID of aHome, a home of the first group, that its leader's latest allocation block holds and that no turn has taken: the block's last serial (§1.1.1; TM5's slice 5e2)."
	| blocks |
	blocks := (((self ask: #committedLog) select: [ :each | each home = aHome ]) collect: [ :each | TesseraTce decode: each payload ]) select: [ :each | each first = 68 ].
	^ TesseraOids oidOfHome: aHome serial: (blocks last at: 5)
]

{ #category : #helpers }
TesseraGroupCase >> publicationRevisionsOf: aHome [
	"The revisions of the observations of publication (OBP, record 77, log type publicationObservation since TESSERA v1.6's slice 5o) in the committed log of aHome, a home of the first group, in log order (§2.3; TM5's slice 5e1)."
	^ (((self ask: #committedLog) select: [ :each | each home = aHome and: [ each type = #publicationObservation ] ])
		collect: [ :each | (TesseraTce decode: each payload) at: 3 ]) asArray
]

{ #category : #helpers }
TesseraGroupCase >> unpublished: aReason oid: anOid home: aHome position: aRevision [
	"The REJ of a send to an object under whose OID nothing is published (R7; §1.2 rule 5): aReason #NotYetPublished or #ObjectGone, naming the object anOid in timeline 1, aHome and aRevision."
	| reference |
	reference := TesseraQualifiedReference timeline: 1 oid: anOid.
	aReason = #ObjectGone ifTrue: [ ^ TesseraRecords objectGone: reference home: aHome position: aRevision ].
	^ TesseraRecords notYetPublished: reference home: aHome position: aRevision
]

{ #category : #helpers }
TesseraGroupCase >> assert: aResponse isRecordedAs: aRejection [
	"aResponse is the recorded rejection aRejection, a REJ as TesseraRecords makes it, compared by its canonical bytes (R7)."
	self assert: (aResponse notNil and: [ aResponse isRejected ]) description: 'not rejected: ' , aResponse printString.
	self assert: aResponse outcome = (TesseraTce encode: aRejection) description: 'another rejection: ' , aResponse outcomeRecord printString , ' for ' , aRejection printString
]

{ #category : #helpers }
TesseraGroupCase >> unpublishedOfB: aCount [
	"aCount stand-ins of OIDs of B, the case's home — the first home opened, which supplies —, under which nothing is published: the top serials of its leader's latest allocation block, which no turn of the run takes (§1.1.1; TesseraObservationLoadTest, TesseraObservationRoundsTest, TesseraFetchWindowTest)."
	| blocks last |
	blocks := (((self ask: #committedLog) select: [ :each | each home = configuration home ]) collect: [ :each | TesseraTce decode: each payload ]) select: [ :each | each first = 68 ].
	last := blocks last at: 5.
	^ (0 to: aCount - 1) collect: [ :each | RemoteStandIn for: (Smalltalk at: #TesseraShelfFixture) oid: (TesseraOids oidOfHome: configuration home serial: last - each) timeline: 1 ]
]

{ #category : #helpers }
TesseraGroupCase >> assertNotYetPublished: aResponse oid: anOid [
	"aResponse records Rejected(NotYetPublished) naming anOid, B — the case's home — and the revision of one of B's observations (§1.2 rule 5; R7): a first attempt's outcome, never NotAdmitted(UnstagedDependency)."
	| revisions |
	self assert: (aResponse notNil and: [ aResponse isRejected ]) description: 'not rejected: ' , aResponse printString.
	revisions := self publicationRevisionsOf: configuration home.
	self assert: (revisions anySatisfy: [ :each | aResponse outcome = (TesseraTce encode: (self unpublished: #NotYetPublished oid: anOid home: configuration home position: each)) ]) description: 'another rejection: ' , aResponse outcomeRecord printString
]

{ #category : #helpers }
TesseraGroupCase >> reserve: aKind number: aNumber for: aHome [
	"The range of aKind (#oids or #effectIds) numbered aNumber, 2 or more, that the identity authority reserves to aHome's first incarnation now (TesseraAuthority range:of:for:incarnation:), as { low. high }, noted in the world's log so that the run's history carries it as a reservation event (TesseraWorld noteReservation:; the history format's version 6) — a range a home's leader takes through the world is noted there by the world itself."
	| range |
	range := (authority request: #range:of:for:incarnation: withArguments: { aNumber. aKind. aHome. 1 }) observation value.
	(world request: #noteReservation: with: { aHome. aKind. aNumber. range first. range last } asReadOnlyCopy) observation value.
	^ range
]

{ #category : #running }
TesseraGroupCase >> prepareWorld [
	"What a case sets in the world before its voters boot: nothing here; a case of leaders that do not stay sets each voter's timer base (TesseraWorld timerBase:node:; TM6's slice 6d2b)."
	^ self
]

{ #category : #running }
TesseraGroupCase >> isOutsideTheFormat [
	"Whether this case sends its homes an operation that no operation specification of the history format has, so that the checker could not decide its history (TesseraGroupTest printEveryCase leaves it out): no, here. Its own assertions judge its run."
	^ false
]

{ #category : #running }
TesseraGroupCase >> isCounterexample [
	"Whether this case runs a broken variant on purpose, one that §7.3 says the run must catch, so that its history is a counterexample for the checker and none of the run's histories (TesseraGroupTest printEveryCase): no, here."
	^ false
]
