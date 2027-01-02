"Three node loops (TesseraNodeLoop) in one process of one image, as three node processes will run them (slice 3d): each over a file store on a memory disk (TesseraMemoryDisk), listening on a loopback port the system chooses and connected to the other two by channels over real connections (hood item H4; the image's own listeners are granted, T32), as a machine of its own (TesseraTestDeployment), each with its home replica's actor, which reaches its loop through a TesseraNodeAddress. setUp makes the authority, the home's configuration, the addresses and the homes, and starts the loops in a Task (runLoopsAt:homes:group:); tearDown stops them. Every wait is bounded (waitUntil:millis:), so that a failing test never leaves a home waiting on a loop."
Class {
	#name : #TesseraNodeLoopTest,
	#superclass : #TestCase,
	#instVars : [ 'authority', 'configuration', 'addresses', 'homes', 'task' ],
	#category : 'Tessera-Node-Tests'
}

{ #category : #running }
TesseraNodeLoopTest class >> runLoopsAt: someAddresses homes: someHomes group: aGroup [
	"Run one loop per address in this process (loopsAt:homes:group:) until each is stopped; answer how many passes ran."
	^ TesseraNodeLoop run: (self loopsAt: someAddresses homes: someHomes group: aGroup)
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
	"A test that needs real time is skipped on a virtual clock (sleepsInRealTime): it runs in the image and under the parallel executor. The tick interval is scaled to 0.64 s, so that ticks come every 10 ms at first (§1.5; a gate run scales it and reports it)."
	| homeId theAddresses theHomes theGroup runner |
	((self realTimeTests includes: self selector) and: [ self sleepsInRealTime not ])
		ifTrue: [ ^ self skip: 'a virtual clock (manytalk test''s reference executor): real-time loops run in the image and under --parallel' ].
	authority := (Actor spawn: TesseraAuthority with: (ActorSpec build: [ :spec | spec name: 'tessera authority'; arguments: 'tessera-node' utf8Encoded ])) reference.
	homeId := (authority request: #createHome) observation value.
	configuration := (TesseraHomeConfiguration
		home: homeId
		timeline: 1
		group: self group
		root: #TesseraStock
		classes: #(#TesseraStock)
		serials: (authority request: #reserveOidsFor:incarnation: with: homeId with: 1) observation value
		effects: (authority request: #reserveEffectIdsFor:incarnation: with: homeId with: 1) observation value
		manifest: (TesseraSha384 digestOf: 'tessera-node' utf8Encoded)
		credential: (authority request: #credentialBytes) observation value
		floor: (authority request: #floorBytes) observation value) withTicksOf: 640000 rateBound: 101 / 100.
	configuration := self boundForTheTest: configuration.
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
	self waitUntil: [ addresses allSatisfy: [ :each | (each life at: 1) = 2 ] ] millis: TesseraTestDeployment stoppingMillis
]

{ #category : #tests }
TesseraNodeLoopTest >> testAStoppedLoopIsAnsweredByThePortItself [
	| port |
	self tearDown.
	port := (addresses at: 1) newPort.
	self assert: port committedIndex equals: 0.
	self assert: (port leaderTermFor: nil) equals: #notLeader.
	self assert: (port proposeTickFor: 1) equals: nil.
	self should: [ port propose: #noOp home: 1 payload: #[] term: nil whileWaiting: [ :token | nil ] ] raise: TesseraCrash
]

{ #category : #tests }
TesseraNodeLoopTest >> testThreeLoopsElectCommitAndApply [
	| var leader root target alice response var digests |
	leader := nil.
	self assert: (self waitUntil: [ (leader := self leader) notNil ] millis: self patience) description: 'one leader'.
	root := ((homes at: leader) request: #open) observation value.
	target := RemoteStandIn for: TesseraStock oid: root oid timeline: 1.
	alice := self sessionFor: 'alice'.
	response := ((homes at: leader) request: #submit: with: (Tessera attemptOn: target requestId: (alice requestId: 'deploy') send: #replenish: withArguments: #(2) attempt: 1)) observation value.
	self assert: response isCommitted.
	self assert: response result equals: 2.
	digests := nil.
	self assert: (self waitUntil: [ (digests := self digests) asSet size = 1 ] millis: self patience) description: 'every replica applied the same entries (§2.2)'.
	self assert: (homes allSatisfy: [ :each | (each request: #revision) observation value > 0 ]) description: 'every replica holds the home'.
	self assert: ((addresses at: 1) newPort startOf: 1) equals: 0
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
	"The loop's answer to a question, or nil when none comes within the patience."
	| cell |
	cell := SharedQueue new: 1.
	(SharedQueue on: (addresses at: aNode) inbox) nextPut: { aSelector. someArguments asReadOnlyCopy. cell reference } asReadOnlyCopy.
	(self waitUntil: [ cell isEmpty not ] millis: self patience) ifFalse: [ ^ nil ].
	^ cell next
]

{ #category : #tests }
TesseraNodeLoopTest >> testTheHomeOpensOnceOnWhicheverNodeLeads [
	"Each node asks its own replica to open the home, as TesseraNodeMain's do, until every replica holds the root: one genesis, a PlacementControl entry (§2.1's HomeCreate), on whichever node leads (TesseraHome openIfLeading), and the same root everywhere."
	| var roots entries |
	roots := #().
	self assert: (self waitUntil: [
			roots := (homes collect: [ :each | (each request: #openIfLeading) observation value ]) asArray.
			roots allSatisfy: [ :each | each notNil ] ]
		millis: self patience) description: 'every replica holds the root'.
	self assert: (roots collect: [ :each | each oid ]) asSet size equals: 1.
	entries := self ask: #entriesFrom with: #(1) at: 1.
	self assert: (entries select: [ :each | each type = #placementControl ]) size equals: 1
]

{ #category : #tests }
TesseraNodeLoopTest >> testEveryNodeBuildsTheSameConfiguration [
	"The nodes of a group, and a caller for its history's header, each in a process of its own, build one configuration from the facts that the identity authority answers, whichever machine asks (TesseraNodeMain)."
	| facts configurations |
	facts := (TesseraTestDeployment authorityOf: 'tm3' leaseMillis: 4000 homes: 1) deploymentFactsOf: 1.
	configurations := #('node-1' 'node-2' 'alice') collect: [ :each | | trust |
		trust := TesseraTestDeployment trustOf: each deployment: 'tm3'.
		TesseraNodeMain configurationFromFacts: (TesseraNodeMain facts: facts judgedBy: trust) index: 1 root: #TesseraStock classes: #(#TesseraStock) trust: trust ].
	self assert: (configurations collect: [ :each | { each home. each timeline. each group. each manifest. each credential. each floor. each lowSerial. each highSerial. each lowEffect. each highEffect. each rootClass. each classNames } ]) asSet size equals: 1
]

{ #category : #helpers }
TesseraNodeLoopTest >> patience [
	"How long a wait on the loops may take (TesseraTestDeployment patienceMillis); they elect and commit within a few seconds (elections after 2 to 4 s, TesseraNodeLoop defaultTiming) in the image and under the parallel executor, where sleeps take real time (sleepsInRealTime)."
	^ TesseraTestDeployment patienceMillis
]

{ #category : #running }
TesseraNodeLoopTest >> sleepsInRealTime [
	"Whether a sleep here takes real time, asked before any loop runs, with nothing else to run. manytalk test's reference executor keeps a virtual clock, on which such a sleep ends at once and any sleep ends only when no I/O is pending (ADR-011's notes WS-K3), so that loops polling sockets crawl at the pace of the I/O's time limits; the image, run, serve and the parallel executor sleep on the monotonic clock."
	^ TesseraTestDeployment sleepsInRealTime
]

{ #category : #running }
TesseraNodeLoopTest >> realTimeTests [
	"The tests that need the loops' elections and heartbeats in real time."
	^ #(#testAProposalOfAnotherTermIsLost #testRequestsOutOfMemoryHoldNobodyUp #testThreeLoopsElectCommitAndApply #testTheHomeOpensOnceOnWhicheverNodeLeads #testTheLeadersVoterTicksWhileItsHomeWaits #testWhatALeaderAnsweredLastIsAppliedOnceItIsGone)
]

{ #category : #tests }
TesseraNodeLoopTest >> testTheLeadersVoterTicksWhileItsHomeWaits [
	"The ledger of elapsed time on real loops (§1.5, TM4's slice 4a): while the leader's home waits (a probe), its voter commits ticks — its commit index, then its loop's clock in microseconds — and every replica credits the same, never more than the real time that passed."
	| var leader var ticks var ledgers start |
	leader := nil.
	self assert: (self waitUntil: [ (leader := self leader) notNil ] millis: self patience) description: 'one leader'.
	((homes at: leader) request: #open) observation value.
	start := SystemClock monotonicMillis.
	homes do: [ :each | (each request: #probe: with: true) observation value ].
	ticks := #().
	self assert: (self waitUntil: [
			ticks := ((self ask: #entriesFrom with: #(1) at: leader) ifNil: [ #() ]) select: [ :each | each type = #tick ].
			ticks size >= 6 ]
		millis: self patience) description: 'the leader''s voter commits ticks'.
	homes do: [ :each | (each request: #probe: with: false) observation value ].
	self assert: (ticks allSatisfy: [ :each | ((TesseraTce decode: each payload) at: 3) < each index ]) description: 'a tick carries a position committed before it'.
	ledgers := #().
	self assert: (self waitUntil: [
			ledgers := (homes collect: [ :each | (each request: #ledger) observation value ]) asArray.
			(ledgers collect: [ :each | each first ]) asSet size = 1 and: [ ledgers first first > 0 ] ]
		millis: self patience) description: 'every replica credits the same'.
	self assert: ledgers first first <= ((SystemClock monotonicMillis - start) * 1000) description: 'never more than the real time that passed'
]

{ #category : #running }
TesseraNodeLoopTest class >> loopsAt: someAddresses homes: someHomes group: aGroup [
	"One loop per address, each over a file store on a memory disk and the connections of a machine of its own (TesseraTestDeployment), listening on a port the system chooses and told its peers' ports; not yet started."
	| loops |
	loops := ((1 to: someAddresses size) collect: [ :i |
		TesseraNodeLoop
			address: (someAddresses at: i)
			peers: ((1 to: someAddresses size) reject: [ :each | each = i ])
			group: aGroup
			store: (TesseraFileStore node: i disk: TesseraMemoryDisk empty quota: 64 * 1024 * 1024)
			home: (someHomes at: i)
			timing: TesseraNodeLoop defaultTiming ]) asArray.
	loops do: [ :each | TesseraTestDeployment equip: each deployment: 'tessera-node' ].
	TesseraTestDeployment listen: loops.
	^ loops
]

{ #category : #helpers }
TesseraNodeLoopTest >> sessionFor: aCallerName [
	"A new session of aCallerName from the identity authority that set the test up."
	^ TesseraSession issuedBy: authority to: aCallerName utf8Encoded
]

{ #category : #tests }
TesseraNodeLoopTest >> testLoopsMadeAtTheSameInstantDrawApart [
	"Loops made within the same millisecond draw from generators of their own (TesseraNodeLoop newRandom): two voters with one sequence of election timeouts would split every vote. A hundred generators, made one after the other, begin with a hundred different values."
	| firsts |
	firsts := (1 to: 100) collect: [ :i | TesseraNodeLoop newRandom next ].
	self assert: firsts asSet size equals: 100
]

{ #category : #tests }
TesseraNodeLoopTest >> testANodeRunsOnlyAsItsOwnVoter [
	"A node's process does not start where the group's voter of its number is another machine, there is no such voter, or its machine is certified as no replica of the group (TesseraNodeMain checkVoter:trust:)."
	| facts second alice |
	facts := (TesseraTestDeployment authorityOf: 'tm3' leaseMillis: 4000 homes: 1) deploymentFactsOf: 1.
	second := TesseraTestDeployment trustOf: 'node-2' deployment: 'tm3'.
	alice := TesseraTestDeployment trustOf: 'alice' deployment: 'tm3'.
	(self nodeMain: 2) checkVoter: facts trust: second.
	self should: [ (self nodeMain: 1) checkVoter: facts trust: second ] raise: TesseraTrustRefused.
	self should: [ (self nodeMain: 4) checkVoter: facts trust: second ] raise: TesseraTrustRefused.
	self assert: (TesseraNodeMain replicaRoleOf: second) equals: (TesseraTrustRecords replicaOfGroup: 1).
	self should: [ TesseraNodeMain replicaRoleOf: alice ] raise: TesseraTrustRefused.
	self should: [ (self nodeMain: 2) checkVoter: (((facts copyFrom: 1 to: 7) copyWith: 2) , (facts copyFrom: 9 to: facts size)) trust: second ] raise: TesseraTrustRefused
]

{ #category : #tests }
TesseraNodeLoopTest >> testEachEventIsToldAsItHappens [
	"A loop that was told whom gives each event on as it notes it, and a node says it as a line (TesseraNodeLoop telling:, TesseraNodeMain tellsEvents:)."
	| loop told |
	loop := TesseraNodeLoop
		address: (TesseraNodeAddress node: 1 inbox: TesseraNodeAddress newInbox life: TesseraNodeAddress newLife)
		peers: #(2 3)
		group: self group
		store: (TesseraFileStore node: 1 disk: TesseraMemoryDisk empty quota: 64 * 1024 * 1024)
		home: nil
		timing: TesseraNodeLoop defaultTiming.
	told := OrderedCollection new.
	loop note: #(#follower 1).
	loop telling: [ :each | told add: each ].
	loop note: #(#leader 2).
	self assert: told size equals: 1.
	self assert: (told first copyFrom: 2 to: 3) equals: #(#leader 2) asArray.
	self assert: ((self nodeMain: 2) lineOf: { 512. #ended. 'node-3' utf8Encoded. 'no answer' }) equals: 'tessera node 2 at 512 ms: ended node-3 no answer'.
	self assert: ((self nodeMain: 2) lineOf: { 9. #trust. 5. 2 }) equals: 'tessera node 2 at 9 ms: trust 5 2'
]

{ #category : #helpers }
TesseraNodeLoopTest >> nodeMain: anId [
	^ TesseraNodeMain node: anId peerPorts: #(1 2 3) clientPorts: #(4 5 6) authorityPort: 7
]

{ #category : #tests }
TesseraNodeLoopTest >> testAVoterThatStopsSaysWhy [
	"A node whose voter's store is damaged runs on and answers nobody (§2.1, §7.3): it says so, once, with the store's reason. The wait does not sleep: the loops that setUp started have I/O pending, and on a virtual clock no sleep ends while that is so (sleepsInRealTime)."
	| disk loop told deadline |
	disk := TesseraMemoryDisk empty.
	TesseraFileStore node: 1 disk: disk quota: 1000000.
	disk damage: 'raft/vote-1' at: 15.
	loop := TesseraNodeLoop
		address: (TesseraNodeAddress node: 1 inbox: TesseraNodeAddress newInbox life: TesseraNodeAddress newLife)
		peers: #(2 3)
		group: self group
		store: (TesseraFileStore node: 1 disk: disk quota: 1000000)
		home: nil
		timing: #(1 2 1 8).
	TesseraTestDeployment equip: loop deployment: 'tessera-node'.
	told := OrderedCollection new.
	loop telling: [ :each | (each at: 2) = #stopped ifTrue: [ told add: each ] ].
	loop start.
	deadline := SystemClock monotonicMillis + 5000.
	[ told isEmpty and: [ SystemClock monotonicMillis < deadline ] ] whileTrue: [ loop pass ].
	3 timesRepeat: [ loop pass ].
	loop stop.
	self assert: told size equals: 1.
	self assert: ((told first at: 3) includesSubstring: 'fails its checksum') description: (told first at: 3)
]

{ #category : #helpers }
TesseraNodeLoopTest >> boundForTheTest: aConfiguration [
	"aConfiguration; where the heap is to run out, with a bound on what a turn allocates that lies above what any heap has."
	^ self selector == #testRequestsOutOfMemoryHoldNobodyUp
		ifTrue: [ aConfiguration withPrivateHeap: (1 bitShift: 42) ]
		ifFalse: [ aConfiguration ]
]

{ #category : #tests }
TesseraNodeLoopTest >> testRequestsOutOfMemoryHoldNobodyUp [
	"Six requests come to the leader's home at once, as a node's server hands them over: five whose blocks ask for a tebibyte, each of which ends the process of the turn that serves it, and bob's behind them. Nothing else asks the home for anything, and bob has his answer all the same; the five hear that the outcome is unknown (TesseraHomeWarden)."
	| var leader root target alice bob greedy cells deliveries answers |
	leader := nil.
	self assert: (self waitUntil: [ (leader := self leader) notNil ] millis: self patience) description: 'one leader'.
	root := ((homes at: leader) request: #open) observation value.
	target := RemoteStandIn for: TesseraStock oid: root oid timeline: 1.
	alice := self sessionFor: 'alice'.
	bob := self sessionFor: 'bob'.
	greedy := (1 to: 5) collect: [ :i | Tessera attemptOn: target requestId: (alice requestId: 'greedy ' , i printString) provided: #() do: [ (ByteArray new: 1099511627776) size ] attempt: 1 ].
	cells := ((1 to: 6) collect: [ :i | SharedQueue new: 1 ]) asArray.
	deliveries := (greedy asArray , { Tessera attemptOn: target requestId: (bob requestId: 'b1') send: #replenish: withArguments: #(2) attempt: 1 }) with: cells collect: [ :attempt :cell | { attempt. #submit:. cell reference } asReadOnlyCopy ].
	(homes at: leader) send: #worldServe: withArguments: { deliveries asArray asReadOnlyCopy } asReadOnlyCopy.
	self assert: (self waitUntil: [ cells noneSatisfy: [ :each | each isEmpty ] ] millis: 20000) description: 'everybody is answered'.
	answers := (cells collect: [ :each | each next ]) asArray.
	self assert: answers last result equals: 2.
	self assert: ((answers copyFrom: 1 to: 5) allSatisfy: [ :each | each kind == #outcomeUnknown ])
]

{ #category : #tests }
TesseraNodeLoopTest >> testWhatALeaderAnsweredLastIsAppliedOnceItIsGone [
	"The leader's loop stops as soon as its home has answered a sale, mostly before the heartbeat that tells the others that the sale is committed. Nobody asks the home anything more. The next leader finds the sale in its log and makes itself ready for it (TesseraHome holdsUndecidedWork), so that both nodes that are left hold the sale's shipment soon, and not at the next request."
	| var leader home root target alice sale others |
	leader := nil.
	self assert: (self waitUntil: [ (leader := self leader) notNil ] millis: self patience) description: 'one leader'.
	home := homes at: leader.
	root := (home request: #open) observation value.
	target := RemoteStandIn for: TesseraStock oid: root oid timeline: 1.
	alice := self sessionFor: 'alice'.
	self assert: (home request: #submit: with: (Tessera attemptOn: target requestId: (alice requestId: 'deploy') send: #replenish: withArguments: #(2) attempt: 1)) observation value isCommitted.
	self assert: (self waitUntil: [ self digests asSet size = 1 ] millis: self patience) description: 'every replica holds the stock'.
	sale := (home request: #submit: with: (Tessera attemptOn: target requestId: (alice requestId: 'order-a') send: #sellOneFor: withArguments: #('order-a') attempt: 1)) observation value.
	(SharedQueue on: (addresses at: leader) inbox) nextPut: { #stop. #(). nil } asReadOnlyCopy.
	self assert: sale isCommitted.
	others := (homes reject: [ :each | each == home ]) asArray.
	self assert: others size equals: 2.
	self assert: (self waitUntil: [ others allSatisfy: [ :each | (each request: #outboxStates) observation value size = 1 ] ] millis: self patience // 2) description: 'the shipment at the nodes that are left, whose homes are at the revisions ' , (others collect: [ :each | (each request: #revision) observation value ]) asArray printString , '; the sale''s is ' , sale revision printString
]

{ #category : #tests }
TesseraNodeLoopTest >> testANodeOfOneHomeTellsItsStore [
	"After an update from an earlier version the base record names no homes. One start with the node's one home completes it, so that a home added later is known to be new."
	| disk var store |
	disk := TesseraMemoryDisk empty.
	store := TesseraNodeMain storeOf: 1 homes: { 1 } on: disk lineage: 1.
	store attach: #w.
	1 to: 4 do: [ :i | store append: (TesseraLogEntry group: #[7] term: 1 index: i home: 1 type: #noOp payload: #[1]) by: #w ].
	store putCheckpoint: #[1 2 3] home: 1 cut: 3 by: #w.
	store compactThrough: 3 by: #w.
	disk replace: 'raft/base' bytes: (TesseraFileStore recordOf: (TesseraTce encode: { 3. 1 })).
	TesseraNodeMain storeOf: 1 homes: { 1 } on: disk lineage: 1.
	store := TesseraNodeMain storeOf: 1 homes: { 1. 2 } on: disk lineage: 1.
	self assert: { store baseHomes. store startOf: 2 } equals: { { 1 }. 3 }
]

{ #category : #'review-tm9d' }
TesseraNodeLoopTest >> testTheLogOfTwoHomesThatCheckpointInTurnIsShortened [
	"Each home's inclusion record is applied before the other one cuts its next checkpoint, so that one copy is always older. What both cover goes."
	| store loop bases |
	store := TesseraFileStore node: 1 disk: TesseraMemoryDisk empty quota: 10000000.
	loop := TesseraNodeLoop
		address: (TesseraNodeAddress node: 1 inbox: TesseraNodeAddress newInbox life: TesseraNodeAddress newLife)
		peers: #(2 3)
		group: 'g' utf8Encoded
		store: store
		homes: { { 2. nil }. { 3. nil } }
		timing: TesseraNodeLoop defaultTiming.
	bases := (1 to: 12) collect: [ :i | | home |
		home := i \\ 2 + 2.
		1 to: 5 do: [ :k | store append: (TesseraLogEntry group: 'g' utf8Encoded term: 1 index: i - 1 * 5 + k home: home type: #noOp payload: #[1 2 3]) by: 1 ].
		store putCheckpoint: #[1 2 3] home: home cut: i * 5 by: 1.
		loop answer: { #compactThrough. { i * 5. home }. nil } into: OrderedCollection new.
		store base ].
	self assert: store coveredCut equals: 55.
	self assert: bases last = 55 description: 'the bases ' , bases asArray printString
]

{ #category : #tests }
TesseraNodeLoopTest >> testAProposalOfAnotherTermIsLost [
	"The loop hands the voter the term that a home was made ready in (TesseraHome ensureReady): a proposal of another one is answered as one whose leadership was lost, and nothing is appended."
	| leader port term before |
	self waitUntil: [ self leader notNil ] millis: 20000.
	leader := self leader.
	port := (addresses at: leader) newPort.
	term := port leaderTermFor: nil.
	before := port committedIndex.
	self should: [ port propose: #noOp home: 1 payload: (TesseraTce encode: { 69. 1. nil }) term: term + 1 whileWaiting: [ :token | nil ] ] raise: TesseraLeadershipLost.
	self assert: port committedIndex equals: before
]
