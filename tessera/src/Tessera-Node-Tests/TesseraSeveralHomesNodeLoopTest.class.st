"Three node loops (TesseraNodeLoop) in one process of one image, each running a replica of each of two homes of one group (TM5's slice 5i1; T52), as three node processes of a deployment of two homes do (TesseraNodeMain): each loop over a file store on a memory disk, on a loopback port the system chooses, its replicas reaching it through addresses that name their homes (TesseraNodeAddress forHome:). homes holds, by node, { home ID. replica } for each home; each home's root is a shop (TesseraShopFixture, with its items and shelves). Each home opens once, on whichever node leads, and commits on every node; proposals of the two homes made at once both commit, each home having its own waiting proposal (one unresolved entry per home, §1.2).

Staging across the homes (TM5's slice 5i2): each loop holds its node's machine credential (TesseraNodeMain machineCredentialFromIssuer:machine:group:), under which its replicas answer stagings. A request whose binding declares an object of the other home goes into the home's queue with a reply cell, as a node's server hands it (queued:index:; TesseraHome worldServe:), and its answer comes after the staging, in a later turn: a declared read of a published catalogue of home 1 is staged from the node's own replica of home 1 and the request at home 2 commits; a declared read of an OID of home 1 that no turn published is observed at that replica, and the request is rejected NotYetPublished. TesseraLeasedSeveralHomesNodeLoopTest runs these tests again under leases, with a lookup at the authority's process. Like TesseraNodeLoopTest's real-time tests, these are skipped on a virtual clock (manytalk test's reference executor) and run in the image and under the parallel executor.

Each store's quota is 8 MiB (storeQuota), so that a home's is 1 MiB: a home its reads fill refuses the next, asks for room and is read again once both homes checkpointed (testAHomeItsReadsFillIsReadAgain; TM6's slice 6i2)."
Class {
	#name : #TesseraSeveralHomesNodeLoopTest,
	#superclass : #TestCase,
	#instVars : [ 'authority', 'configurations', 'addresses', 'homes', 'task' ],
	#category : 'Tessera-Node-Tests'
}

{ #category : #running }
TesseraSeveralHomesNodeLoopTest class >> loopsAt: someAddresses homes: someHomes group: aGroup [
	"One loop per address (loopsAt:homes:group:credentials:), holding no machine credential."
	^ self loopsAt: someAddresses homes: someHomes group: aGroup credentials: nil
]

{ #category : #running }
TesseraSeveralHomesNodeLoopTest class >> runLoopsAt: someAddresses homes: someHomes group: aGroup [
	"Run one loop per address in this process, holding no machine credential (runLoopsAt:homes:group:credentials:)."
	^ self runLoopsAt: someAddresses homes: someHomes group: aGroup credentials: nil
]

{ #category : #helpers }
TesseraSeveralHomesNodeLoopTest >> ask: aSelector with: someArguments at: aNode [
	"The loop's answer to a question, or nil when none comes within the patience."
	| cell |
	cell := SharedQueue new: 1.
	(SharedQueue on: (addresses at: aNode) inbox) nextPut: { aSelector. someArguments asReadOnlyCopy. cell reference } asReadOnlyCopy.
	(self waitUntil: [ cell isEmpty not ] millis: self patience) ifFalse: [ ^ nil ].
	^ cell next
]

{ #category : #helpers }
TesseraSeveralHomesNodeLoopTest >> digestsOf: anIndex [
	"Every node's state digest of the anIndex-th home."
	^ ((1 to: 3) collect: [ :node | ((self replicaOf: anIndex at: node) request: #stateDigest) observation value ]) asArray
]

{ #category : #running }
TesseraSeveralHomesNodeLoopTest >> group [
	^ 'group-node' utf8Encoded
]

{ #category : #helpers }
TesseraSeveralHomesNodeLoopTest >> leader [
	"The node that leads, when exactly one does, else nil."
	| leaders |
	leaders := ((1 to: 3) collect: [ :each | self ask: #status with: #() at: each ]) select: [ :each | each notNil and: [ (each at: 2) = #leader ] ].
	leaders size = 1 ifFalse: [ ^ nil ].
	^ leaders first first
]

{ #category : #running }
TesseraSeveralHomesNodeLoopTest >> newConfiguration [
	"A further home of the deployment, of root TesseraShopFixture, which publishes and reads objects of another home (TM5's slice 5i2), its ticks scaled to 0.64 s as TesseraNodeLoopTest's are."
	| homeId |
	homeId := (authority request: #createHome) observation value.
	^ (TesseraHomeConfiguration
		home: homeId
		timeline: 1
		group: self group
		root: #TesseraShopFixture
		classes: #(#TesseraShopFixture #TesseraItemFixture #TesseraShelfFixture)
		serials: (authority request: #reserveOidsFor:incarnation: with: homeId with: 1) observation value
		effects: (authority request: #reserveEffectIdsFor:incarnation: with: homeId with: 1) observation value
		manifest: (TesseraSha384 digestOf: 'tessera-node' utf8Encoded)
		credential: (authority request: #credentialBytes) observation value
		floor: (authority request: #floorBytes) observation value) withTicksOf: 640000 rateBound: 101 / 100
]

{ #category : #helpers }
TesseraSeveralHomesNodeLoopTest >> openAll [
	"Ask every replica to open its home, as TesseraNodeMain's nodes do, until every replica holds its root; answer the roots by home, then node."
	| var roots |
	roots := #().
	self assert: (self waitUntil: [
			roots := ((1 to: 2) collect: [ :index | ((1 to: 3) collect: [ :node | ((self replicaOf: index at: node) request: #openIfLeading) observation value ]) asArray ]) asArray.
			roots allSatisfy: [ :each | each allSatisfy: [ :root | root notNil ] ] ]
		millis: self patience) description: 'every replica of each home holds its root'.
	^ roots
]

{ #category : #helpers }
TesseraSeveralHomesNodeLoopTest >> patience [
	"How long a wait on the loops may take: 20 s, as TesseraNodeLoopTest's."
	^ 20000
]

{ #category : #helpers }
TesseraSeveralHomesNodeLoopTest >> replenish: aCount index: anIndex token: aToken [
	"A request of alice's to the anIndex-th home's root at the node that leads, stocking aCount widgets, sent and not yet answered."
	| leader root |
	leader := self leader.
	root := ((self replicaOf: anIndex at: leader) request: #openIfLeading) observation value.
	^ (self replicaOf: anIndex at: leader) request: #submit: with: (Tessera attemptOn: (RemoteStandIn for: TesseraShopFixture oid: root oid timeline: 1) requestId: ((self sessionOf: 'alice') requestId: aToken) send: #stock:count: withArguments: { 'widget'. aCount } attempt: 1)
]

{ #category : #helpers }
TesseraSeveralHomesNodeLoopTest >> replicaOf: anIndex at: aNode [
	"The replica of the anIndex-th home on node aNode."
	^ ((homes at: aNode) at: anIndex) last
]

{ #category : #running }
TesseraSeveralHomesNodeLoopTest >> setUp [
	"Two homes of one group, each with its own configuration from one authority, a replica of each on each of three loops, each loop holding its node's machine credential (machine node-<i>, a replica of group 1; TesseraNodeMain machineCredentialFromIssuer:machine:group:), under which its replicas answer each other's stagings (TM5's slice 5i2), and the records of both homes' first reservations of OIDs, as TesseraNodeMain gives them (TesseraNodeLoop firstRanges:; TESSERA v1.6, slice 5m)."
	| theConfigurations theAddresses theHomes theGroup theCredentials theRanges issuer runner |
	self sleepsInRealTime ifFalse: [ ^ self skip: 'a virtual clock (manytalk test''s reference executor): real-time loops run in the image and under --parallel' ].
	authority := (Actor spawn: TesseraAuthority with: (ActorSpec build: [ :spec | spec name: 'tessera authority'; arguments: 'tessera-node' utf8Encoded ])) reference.
	theConfigurations := ((1 to: 2) collect: [ :each | self newConfiguration ]) asArray asReadOnlyCopy.
	theAddresses := ((1 to: 3) collect: [ :i | TesseraNodeAddress node: i inbox: TesseraNodeAddress newInbox life: TesseraNodeAddress newLife ]) asArray asReadOnlyCopy.
	theHomes := (theAddresses collect: [ :address |
		(theConfigurations collect: [ :each | { each home. TesseraHome spawnWith: each log: (address forHome: each home) } asReadOnlyCopy ]) asArray asReadOnlyCopy ]) asArray asReadOnlyCopy.
	issuer := (authority request: #credentialBytes) observation value.
	theRanges := (theConfigurations collect: [ :each | { each home. each lowSerial. each highSerial } asReadOnlyCopy ]) asArray asReadOnlyCopy.
	theCredentials := ((1 to: 3) collect: [ :i | { TesseraNodeMain machineCredentialFromIssuer: issuer machine: ('node-' , i printString) utf8Encoded group: 1. 1. theRanges } asReadOnlyCopy ]) asArray asReadOnlyCopy.
	theGroup := self group.
	runner := self class.
	configurations := theConfigurations.
	addresses := theAddresses.
	homes := theHomes.
	task := Task execute: [ runner runLoopsAt: theAddresses homes: theHomes group: theGroup credentials: theCredentials ]
]

{ #category : #running }
TesseraSeveralHomesNodeLoopTest >> sleepsInRealTime [
	"Whether a sleep here takes real time (TesseraNodeLoopTest sleepsInRealTime)."
	| began |
	began := SystemClock monotonicMillis.
	SystemClock sleepMillis: 50.
	^ SystemClock monotonicMillis - began >= 40
]

{ #category : #running }
TesseraSeveralHomesNodeLoopTest >> tearDown [
	"Stop every loop that still runs, and wait until each has (its life cell says 2)."
	addresses isNil ifTrue: [ ^ self ].
	addresses do: [ :each | (each life at: 1) = 2 ifFalse: [ (SharedQueue on: each inbox) nextPut: { #stop. #(). nil } asReadOnlyCopy ] ].
	self waitUntil: [ addresses allSatisfy: [ :each | (each life at: 1) = 2 ] ] millis: self patience
]

{ #category : #tests }
TesseraSeveralHomesNodeLoopTest >> testEachHomeOpensOnceAndCommitsOnEveryNode [
	"Each home opens once, on whichever node leads (one PlacementControl entry each, TesseraHome openIfLeading), its root the same on every node and another than the other home's; a request to each commits, and every node's replica of each home applies the same entries (§2.2)."
	| roots entries first second |
	roots := self openAll.
	self assert: ((roots at: 1) collect: [ :each | each oid ]) asSet size equals: 1.
	self assert: ((roots at: 2) collect: [ :each | each oid ]) asSet size equals: 1.
	self deny: (roots at: 1) first oid = (roots at: 2) first oid.
	entries := self ask: #entriesFrom with: #(1) at: 1.
	self assert: ((entries select: [ :each | each type = #placementControl ]) collect: [ :each | each home ]) asSet size equals: 2.
	first := (self replenish: 2 index: 1 token: 'first') observation value.
	second := (self replenish: 3 index: 2 token: 'second') observation value.
	self assert: first isCommitted description: 'home 1: ' , first printString.
	self assert: second isCommitted description: 'home 2: ' , second printString.
	self assert: (self waitUntil: [ (self digestsOf: 1) asSet size = 1 and: [ (self digestsOf: 2) asSet size = 1 ] ] millis: self patience) description: 'every node applied the same entries of each home'
]

{ #category : #tests }
TesseraSeveralHomesNodeLoopTest >> testTwoHomesProposingAtOnceBothCommit [
	"Requests to the two homes made at once, each pair in flight together, all commit: a proposal of one home leaves the other's waiting proposal waiting (TesseraNodeLoop pending, by home; §1.2: one unresolved entry per home)."
	self openAll.
	1 to: 5 do: [ :round | | first second |
		first := self replenish: round index: 1 token: 'a' , round printString.
		second := self replenish: round index: 2 token: 'b' , round printString.
		self assert: first observation value isCommitted description: 'home 1, round ' , round printString.
		self assert: second observation value isCommitted description: 'home 2, round ' , round printString ]
]

{ #category : #helpers }
TesseraSeveralHomesNodeLoopTest >> waitUntil: aBlock millis: milliseconds [
	"Whether aBlock answers true within milliseconds, asked every 20 ms."
	| deadline |
	deadline := SystemClock monotonicMillis + milliseconds.
	[ aBlock value ] whileFalse: [
		SystemClock monotonicMillis > deadline ifTrue: [ ^ false ].
		SystemClock sleepMillis: 20 ].
	^ true
]

{ #category : #running }
TesseraSeveralHomesNodeLoopTest class >> loopsAt: someAddresses homes: someHomes group: aGroup credentials: someCredentialsOrNil [
	"One loop per address, each over a file store on a memory disk (of storeQuota bytes), running the replicas someHomes holds for its node ({ home ID. replica } each), listening on a port the system chooses and told its peers' ports, and holding its node's machine credential of someCredentialsOrNil, { signed credential. group number } each, under which its replicas answer stagers (TesseraNodeLoop supplierCredential:group:; TM5's slice 5i2), with, as a third element, the records { home. low. high } of the homes' first reservations of OIDs, by which the replicas route a declared OID (TesseraNodeLoop firstRanges:; TESSERA v1.6, slice 5m); not yet started."
	| loops ports |
	loops := ((1 to: someAddresses size) collect: [ :i |
		TesseraNodeLoop
			address: (someAddresses at: i)
			peers: ((1 to: someAddresses size) reject: [ :each | each = i ])
			group: aGroup
			store: (TesseraFileStore node: i disk: TesseraMemoryDisk empty quota: self storeQuota)
			homes: (someHomes at: i)
			timing: TesseraNodeLoop defaultTiming ]) asArray.
	someCredentialsOrNil isNil ifFalse: [
		1 to: loops size do: [ :i | | given |
			given := someCredentialsOrNil at: i.
			(loops at: i) supplierCredential: given first group: (given at: 2).
			given size > 2 ifTrue: [ (loops at: i) firstRanges: (given at: 3) ] ] ].
	ports := (loops collect: [ :each | each listenOn: 0 ]) asArray.
	loops do: [ :each | each peerPorts: ports ].
	^ loops
]

{ #category : #running }
TesseraSeveralHomesNodeLoopTest class >> runLoopsAt: someAddresses homes: someHomes group: aGroup credentials: someCredentialsOrNil [
	"Run one loop per address in this process (loopsAt:homes:group:credentials:) until each is stopped; answer how many passes ran."
	^ TesseraNodeLoop run: (self loopsAt: someAddresses homes: someHomes group: aGroup credentials: someCredentialsOrNil)
]

{ #category : #helpers }
TesseraSeveralHomesNodeLoopTest >> queued: anAttempt index: anIndex [
	"anAttempt delivered to the leader's replica of the anIndex-th home as a node's server hands a caller's request to it (TesseraNodeServer strict:operation:at:; TM5's slice 5i2): into its queue, and answered on a reply cell by whichever turn answers it, after a staging too; nil when no answer comes within the patience."
	| cell |
	cell := SharedQueue new: 1.
	(self replicaOf: anIndex at: self leader) send: #worldServe: withArguments: { { { anAttempt. #submit:. cell reference } asReadOnlyCopy } asReadOnlyCopy }.
	(self waitUntil: [ cell isEmpty not ] millis: self patience) ifFalse: [ ^ nil ].
	^ cell next
]

{ #category : #helpers }
TesseraSeveralHomesNodeLoopTest >> attemptAt: anIndex send: aSelector with: someArguments reading: someReads token: aToken [
	"Alice's first attempt of aSelector at the anIndex-th home's root, its binding declaring someReads (stand-ins) for reading (§1.2 rule 2)."
	| root |
	root := ((self replicaOf: anIndex at: self leader) request: #openIfLeading) observation value.
	^ Tessera
		attemptOn: (RemoteStandIn for: TesseraShopFixture oid: root oid timeline: 1)
		reading: someReads
		testing: #()
		requestId: ((self sessionOf: 'alice') requestId: aToken)
		send: aSelector
		withArguments: someArguments
		attempt: 1
]

{ #category : #tests }
TesseraSeveralHomesNodeLoopTest >> testAReadOfAnotherHomeIsStagedFromTheNodesOwnReplica [
	"A request at home 2 that declares for reading a catalogue home 1 published is staged on the leader's node (TM5's slice 5i2; §1.2 rules 3 to 5): its fetch goes through the loop to the node's own replica of home 1, whose answer the node signs with its machine credential as a replica of the group (TesseraNodeLogPort reply:delivery:), the stager verifies it (TesseraHome verifiedBundle:staging:fetch:), and the request commits with the label it read, answered on its reply cell in a later turn than the one it arrived in."
	| published shelf label |
	self openAll.
	published := self queued: (self attemptAt: 1 send: #publishCatalogue:of: with: #(2 8) reading: #() token: 'catalogue') index: 1.
	self assert: (published notNil and: [ published isCommitted ]) description: 'published: ' , published printString.
	shelf := RemoteStandIn for: TesseraShelfFixture oid: published result oid timeline: 1.
	label := self queued: (self attemptAt: 2 send: #labelOf: with: { shelf } reading: { shelf } token: 'label') index: 2.
	self assert: (label notNil and: [ label isCommitted ]) description: 'staged: ' , label printString.
	self assert: 'catalogue' equals: label result
]

{ #category : #tests }
TesseraSeveralHomesNodeLoopTest >> testAnUnpublishedReadIsObservedAtTheNodesOwnReplica [
	"A request at home 2 that declares for reading an OID of home 1 under which nothing is published — the last serial of home 1's latest allocation block, which no turn took — awaits an observation of publication (TM5's slice 5i2; §1.2 rule 5; §2.3): the request goes through the loop to the node's own replica of home 1, which leads, logs the observation (OBP, record 77, of log type publicationObservation since TESSERA v1.6's slice 5o) and answers with the node's machine credential, and the attempt is rejected NotYetPublished naming the OID, home 1 and the revision of that observation (R7)."
	| home before blocks oid standIn response after observed |
	self openAll.
	home := (configurations at: 1) home.
	before := self ask: #entriesFrom with: #(1) at: self leader.
	blocks := ((before select: [ :each | each home = home ]) collect: [ :each | TesseraTce decode: each payload ]) select: [ :each | each first = 68 ].
	self assert: blocks notEmpty description: 'home 1 holds an allocation block'.
	oid := TesseraOids oidOfHome: home serial: (blocks last at: 5).
	standIn := RemoteStandIn for: TesseraShelfFixture oid: oid timeline: 1.
	response := self queued: (self attemptAt: 2 send: #labelOf: with: { standIn } reading: { standIn } token: 'unpublished') index: 2.
	self assert: (response notNil and: [ response isRejected ]) description: 'not rejected: ' , response printString.
	after := self ask: #entriesFrom with: #(1) at: self leader.
	observed := ((after select: [ :each | each home = home and: [ each type = #publicationObservation ] ])
		collect: [ :each | (TesseraTce decode: each payload) at: 3 ]) asArray.
	self assert: observed notEmpty description: 'home 1 logged an observation of publication'.
	self
		assert: (observed anySatisfy: [ :each | response outcome = (TesseraTce encode: (TesseraRecords notYetPublished: (TesseraQualifiedReference timeline: 1 oid: oid) home: home position: each)) ])
		description: 'another rejection: ' , response outcomeRecord printString
]

{ #category : #helpers }
TesseraSeveralHomesNodeLoopTest >> sessionOf: aCallerName [
	"A new session of aCallerName, issued by the deployment's authority."
	^ TesseraSession issuedBy: authority to: aCallerName utf8Encoded
]

{ #category : #running }
TesseraSeveralHomesNodeLoopTest class >> storeQuota [
	"Each loop's store quota, Appendix A's Q scaled to 8 MiB (reported, as a gate run must), so that a home's quota is 1 MiB, which some sixteen of the largest reads fill (testAHomeItsReadsFillIsReadAgain; TM6's slice 6i2)."
	^ 8 * 1024 * 1024
]

{ #category : #helpers }
TesseraSeveralHomesNodeLoopTest >> read: aSize index: anIndex [
	"A strict read of aSize bytes at the anIndex-th home's root (TesseraShopFixture bytesOfSize:), delivered as a node's server hands a caller's query to the leader's replica (queued:index:); nil when no node leads just now or no answer comes within the patience."
	| leader root cell |
	leader := self leader.
	leader ifNil: [ ^ nil ].
	root := ((self replicaOf: anIndex at: leader) request: #openIfLeading) observation value.
	cell := SharedQueue new: 1.
	(self replicaOf: anIndex at: leader) send: #worldServe: withArguments: { { {
		TesseraTce encode: (TesseraRecords queryReceiver: (TesseraQualifiedReference timeline: 1 oid: root oid) operation: (TesseraRecords sendOperation: #bytesOfSize:) arguments: { aSize } declared: #()).
		#query:.
		cell reference } asReadOnlyCopy } asReadOnlyCopy }.
	(self waitUntil: [ cell isEmpty not ] millis: self patience) ifFalse: [ ^ nil ].
	^ cell next
]

{ #category : #tests }
TesseraSeveralHomesNodeLoopTest >> testAHomeItsReadsFillIsReadAgain [
	"§2.4 and §7.3 'General resource exhaustion test', item 4, on node loops (TM6's slice 6i2; TesseraHomeQuotaTest on the simulated group): the largest strict reads, logged each with its result, fill home 1's quota, and the next is Unavailable(ResourceExhausted). No completion waits for an inclusion, so no home would cut a checkpoint by itself; the refusal asks for room (TesseraHome askForRoom, TesseraNodeLoop wakeAfter:token:home:), both homes checkpoint, the nodes drop their logs, and the read is answered again."
	| var refused var reads |
	self openAll.
	reads := 0.
	[ refused isNil and: [ reads < 40 ] ] whileTrue: [ | answer |
		reads := reads + 1.
		answer := self read: 65000 index: 1.
		(answer notNil and: [ answer kind = #unavailable ]) ifTrue: [ refused := answer ] ].
	self assert: refused notNil description: 'the reads fill the home''s quota'.
	self assert: refused text equals: #ResourceExhausted.
	self assert: reads >= 10.
	self assert: (self waitUntil: [ | answer |
			answer := self read: 65000 index: 1.
			answer notNil and: [ answer kind = #read and: [ answer result size = 65000 ] ] ]
		millis: self patience) description: 'the home is read again once its log was dropped'
]
