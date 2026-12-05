"Three node loops (TesseraNodeLoop) in one process of one image, each running a replica of each of two homes of one group (TM5's slice 5i1; T52), as three node processes of a deployment of two homes do (TesseraNodeMain): each loop over a file store on a memory disk, on a loopback port the system chooses, its replicas reaching it through addresses that name their homes (TesseraNodeAddress forHome:). homes holds, by node, { home ID. replica } for each home. Each home opens once, on whichever node leads, and commits on every node; proposals of the two homes made at once both commit, each home having its own waiting proposal (one unresolved entry per home, §1.2). Like TesseraNodeLoopTest's real-time tests, these are skipped on a virtual clock (manytalk test's reference executor) and run in the image and under the parallel executor."
Class {
	#name : #TesseraSeveralHomesNodeLoopTest,
	#superclass : #TestCase,
	#instVars : [ 'authority', 'configurations', 'addresses', 'homes', 'task' ],
	#category : 'Tessera-Node-Tests'
}

{ #category : #running }
TesseraSeveralHomesNodeLoopTest class >> loopsAt: someAddresses homes: someHomes group: aGroup [
	"One loop per address, each over a file store on a memory disk, running the replicas someHomes holds for its node ({ home ID. replica } each), listening on a port the system chooses and told its peers' ports; not yet started."
	| loops ports |
	loops := ((1 to: someAddresses size) collect: [ :i |
		TesseraNodeLoop
			address: (someAddresses at: i)
			peers: ((1 to: someAddresses size) reject: [ :each | each = i ])
			group: aGroup
			store: (TesseraFileStore node: i disk: TesseraMemoryDisk empty quota: 64 * 1024 * 1024)
			homes: (someHomes at: i)
			timing: TesseraNodeLoop defaultTiming ]) asArray.
	ports := (loops collect: [ :each | each listenOn: 0 ]) asArray.
	loops do: [ :each | each peerPorts: ports ].
	^ loops
]

{ #category : #running }
TesseraSeveralHomesNodeLoopTest class >> runLoopsAt: someAddresses homes: someHomes group: aGroup [
	"Run one loop per address in this process (loopsAt:homes:group:) until each is stopped; answer how many passes ran."
	^ TesseraNodeLoop run: (self loopsAt: someAddresses homes: someHomes group: aGroup)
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
	"A further home of the deployment, of root TesseraStock, its ticks scaled to 0.64 s as TesseraNodeLoopTest's are."
	| homeId |
	homeId := (authority request: #createHome) observation value.
	^ (TesseraHomeConfiguration
		home: homeId
		timeline: 1
		group: self group
		root: #TesseraStock
		classes: #(#TesseraStock)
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
	"A request of alice's to the anIndex-th home's root at the node that leads, sent and not yet answered."
	| leader root |
	leader := self leader.
	root := ((self replicaOf: anIndex at: leader) request: #openIfLeading) observation value.
	^ (self replicaOf: anIndex at: leader) request: #submit: with: (Tessera attemptOn: (RemoteStandIn for: TesseraStock oid: root oid timeline: 1) requestId: ((TesseraSession issuedBy: authority to: 'alice' utf8Encoded) requestId: aToken) send: #replenish: withArguments: { aCount } attempt: 1)
]

{ #category : #helpers }
TesseraSeveralHomesNodeLoopTest >> replicaOf: anIndex at: aNode [
	"The replica of the anIndex-th home on node aNode."
	^ ((homes at: aNode) at: anIndex) last
]

{ #category : #running }
TesseraSeveralHomesNodeLoopTest >> setUp [
	"Two homes of one group, each with its own configuration from one authority, a replica of each on each of three loops."
	| theConfigurations theAddresses theHomes theGroup runner |
	self sleepsInRealTime ifFalse: [ ^ self skip: 'a virtual clock (manytalk test''s reference executor): real-time loops run in the image and under --parallel' ].
	authority := (Actor spawn: TesseraAuthority with: (ActorSpec build: [ :spec | spec name: 'tessera authority'; arguments: 'tessera-node' utf8Encoded ])) reference.
	theConfigurations := ((1 to: 2) collect: [ :each | self newConfiguration ]) asArray asReadOnlyCopy.
	theAddresses := ((1 to: 3) collect: [ :i | TesseraNodeAddress node: i inbox: TesseraNodeAddress newInbox life: TesseraNodeAddress newLife ]) asArray asReadOnlyCopy.
	theHomes := (theAddresses collect: [ :address |
		(theConfigurations collect: [ :each | { each home. TesseraHome spawnWith: each log: (address forHome: each home) } asReadOnlyCopy ]) asArray asReadOnlyCopy ]) asArray asReadOnlyCopy.
	theGroup := self group.
	runner := self class.
	configurations := theConfigurations.
	addresses := theAddresses.
	homes := theHomes.
	task := Task execute: [ runner runLoopsAt: theAddresses homes: theHomes group: theGroup ]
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
