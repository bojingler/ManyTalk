"Three node loops (TesseraNodeLoop) in one process of one image, as three node processes will run them (slice 3d): each over a file store on a memory disk (TesseraMemoryDisk), listening on a loopback port the system chooses and connected to the other two by real connections (hood item H4; the image's own listeners are granted, T32), each with its home replica's actor, which reaches its loop through a TesseraNodeAddress. setUp makes the authority, the home's configuration, the addresses and the homes, and starts the loops in a Task (runLoopsAt:homes:group:); tearDown stops them. Every wait is bounded (waitUntil:millis:), so that a failing test never leaves a home waiting on a loop."
Class {
	#name : #TesseraNodeLoopTest,
	#superclass : #TestCase,
	#instVars : [ 'authority', 'configuration', 'addresses', 'homes', 'task' ],
	#category : 'Tessera-Node-Tests'
}

{ #category : #running }
TesseraNodeLoopTest class >> runLoopsAt: someAddresses homes: someHomes group: aGroup [
	"Run one loop per address in this process, each over a file store on a memory disk and listening on a port the system chooses, until each is stopped; answer how many passes ran."
	| loops ports |
	loops := ((1 to: someAddresses size) collect: [ :i |
		TesseraNodeLoop
			address: (someAddresses at: i)
			peers: ((1 to: someAddresses size) reject: [ :each | each = i ])
			group: aGroup
			store: (TesseraFileStore node: i disk: TesseraMemoryDisk empty quota: 64 * 1024 * 1024)
			home: (someHomes at: i)
			timing: TesseraNodeLoop defaultTiming ]) asArray.
	ports := (loops collect: [ :each | each listenOn: 0 ]) asArray.
	loops do: [ :each | each peerPorts: ports ].
	^ TesseraNodeLoop run: loops
]

{ #category : #helpers }
TesseraNodeLoopTest >> ask: aSelector at: aNode [
	"The loop's answer to a question without arguments, or nil when none comes within five seconds."
	^ self ask: aSelector with: #() at: aNode
]

{ #category : #helpers }
TesseraNodeLoopTest >> digests [
	^ (homes collect: [ :each | (each request: #stateDigest) observation value ]) asArray
]

{ #category : #running }
TesseraNodeLoopTest >> group [
	^ 'group-node' utf8Encoded
]

{ #category : #helpers }
TesseraNodeLoopTest >> leader [
	"The node that leads, when exactly one does, else nil."
	| leaders |
	leaders := self statuses select: [ :each | each notNil and: [ (each at: 2) = #leader ] ].
	leaders size = 1 ifFalse: [ ^ nil ].
	^ leaders first first
]

{ #category : #running }
TesseraNodeLoopTest >> setUp [
	| homeId theAddresses theHomes theGroup runner |
	authority := (Actor spawn: TesseraAuthority with: (ActorSpec build: [ :spec | spec name: 'tessera authority'; arguments: 'tessera-node' utf8Encoded ])) reference.
	homeId := (authority request: #createHome) observation value.
	configuration := TesseraHomeConfiguration
		home: homeId
		timeline: 1
		group: self group
		root: #TesseraStock
		classes: #(#TesseraStock)
		serials: (authority request: #reserveOidsFor:incarnation: with: homeId with: 1) observation value
		effects: (authority request: #reserveEffectIdsFor:incarnation: with: homeId with: 1) observation value
		manifest: (TesseraSha384 digestOf: 'tessera-node' utf8Encoded)
		credential: (authority request: #credentialBytes) observation value
		floor: (authority request: #floorBytes) observation value.
	theAddresses := ((1 to: 3) collect: [ :i | TesseraNodeAddress node: i inbox: TesseraNodeAddress newInbox life: TesseraNodeAddress newLife ]) asArray asReadOnlyCopy.
	theHomes := (theAddresses collect: [ :each | TesseraHome spawnWith: configuration log: each ]) asArray asReadOnlyCopy.
	theGroup := self group.
	runner := self class.
	addresses := theAddresses.
	homes := theHomes.
	task := Task execute: [ runner runLoopsAt: theAddresses homes: theHomes group: theGroup ]
]

{ #category : #helpers }
TesseraNodeLoopTest >> statuses [
	^ (1 to: 3) collect: [ :each | self ask: #status at: each ]
]

{ #category : #running }
TesseraNodeLoopTest >> tearDown [
	"Stop every loop that still runs, and wait until each has (its life cell says 2)."
	addresses isNil ifTrue: [ ^ self ].
	addresses do: [ :each | (each life at: 1) = 2 ifFalse: [ (SharedQueue on: each inbox) nextPut: { #stop. #(). nil } asReadOnlyCopy ] ].
	self waitUntil: [ addresses allSatisfy: [ :each | (each life at: 1) = 2 ] ] millis: 10000
]

{ #category : #tests }
TesseraNodeLoopTest >> testAStoppedLoopIsAnsweredByThePortItself [
	| port |
	self tearDown.
	port := (addresses at: 1) newPort.
	self assert: port committedIndex equals: 0.
	self assert: (port leaderTermFor: nil) equals: #notLeader.
	self should: [ port propose: #noOp home: 1 payload: #[] ] raise: TesseraCrash
]

{ #category : #tests }
TesseraNodeLoopTest >> testThreeLoopsElectCommitAndApply [
	| var leader root target alice response var digests |
	leader := nil.
	self assert: (self waitUntil: [ (leader := self leader) notNil ] millis: 20000) description: 'one leader within 20 s'.
	root := ((homes at: leader) request: #open) observation value.
	target := RemoteStandIn for: TesseraStock oid: root oid timeline: 1.
	alice := TesseraSession issuedBy: authority to: 'alice' utf8Encoded.
	response := ((homes at: leader) request: #submit: with: (Tessera attemptOn: target requestId: (alice requestId: 'deploy') send: #replenish: withArguments: #(2) attempt: 1)) observation value.
	self assert: response isCommitted.
	self assert: response result equals: 2.
	digests := nil.
	self assert: (self waitUntil: [ (digests := self digests) asSet size = 1 ] millis: 10000) description: 'every replica applied the same entries (§2.2)'.
	self assert: (homes allSatisfy: [ :each | (each request: #revision) observation value > 0 ]) description: 'every replica holds the home'
]

{ #category : #helpers }
TesseraNodeLoopTest >> waitUntil: aBlock millis: milliseconds [
	"Whether aBlock answers true within milliseconds, asked every 20 ms."
	| deadline |
	deadline := SystemClock monotonicMillis + milliseconds.
	[ aBlock value ] whileFalse: [
		SystemClock monotonicMillis > deadline ifTrue: [ ^ false ].
		SystemClock sleepMillis: 20 ].
	^ true
]

{ #category : #helpers }
TesseraNodeLoopTest >> ask: aSelector with: someArguments at: aNode [
	"The loop's answer to a question, or nil when none comes within five seconds."
	| cell |
	cell := SharedQueue new: 1.
	(SharedQueue on: (addresses at: aNode) inbox) nextPut: { aSelector. someArguments asReadOnlyCopy. cell reference } asReadOnlyCopy.
	(self waitUntil: [ cell isEmpty not ] millis: 5000) ifFalse: [ ^ nil ].
	^ cell next
]

{ #category : #tests }
TesseraNodeLoopTest >> testTheHomeOpensOnceOnWhicheverNodeLeads [
	"Each node asks its own replica to open the home, as TesseraNodeMain's do, until every replica holds the root: one genesis, on whichever node leads (TesseraHome openIfLeading), and the same root everywhere."
	| var roots entries |
	roots := #().
	self assert: (self waitUntil: [
			roots := (homes collect: [ :each | (each request: #openIfLeading) observation value ]) asArray.
			roots allSatisfy: [ :each | each notNil ] ]
		millis: 20000) description: 'every replica holds the root within 20 s'.
	self assert: (roots collect: [ :each | each oid ]) asSet size equals: 1.
	entries := self ask: #entriesFrom with: #(1) at: 1.
	self assert: (entries select: [ :each | each type = #installation ]) size equals: 1
]

{ #category : #tests }
TesseraNodeLoopTest >> testEveryNodeBuildsTheSameConfiguration [
	"Phase 0's authority is deterministic: two fresh ones over the same deployment give the nodes of a group, each in its own process, one configuration (TesseraNodeMain)."
	| configurations |
	configurations := (1 to: 2) collect: [ :i |
		TesseraNodeMain configurationFrom: (TesseraNodeMain newAuthority: 'tm3' utf8Encoded) deployment: 'tm3' utf8Encoded root: #TesseraStock classes: #(#TesseraStock) ].
	self assert: (configurations collect: [ :each | { each home. each group. each manifest. each credential. each floor. each lowSerial. each highSerial } ]) asSet size equals: 1
]
