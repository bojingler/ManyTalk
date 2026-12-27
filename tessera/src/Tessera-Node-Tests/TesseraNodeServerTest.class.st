"TesseraNodeServer and TesseraNodeClient over channels (§6.5.4; TM7's slice 7d), in one image, the machines a deployment's (TesseraTestDeployment). Before a home of a one-voter node, both loops in Tasks of their own, a caller that knows nothing of the home but the node's port asks its facts, builds a key and a binding from them under its session, and is answered as the home's actor answers a caller in its image: the request commits once, its retry answers the same receipt (§1.4), a strict query reads the result (§2.3). Before a replica that keeps what it is handed (TesseraKeepingReplica), every pass the test's own: a delivery that waits for its home holds up nobody else, a home that never answers is answered for, a caller speaks for itself alone and gets no evidence that the server was not told to give, only callers are let in, and an idle channel is closed. Across processes the same exchange is the harness's (T30)."
Class {
	#name : #TesseraNodeServerTest,
	#superclass : #TestCase,
	#instVars : [ 'server', 'replica', 'callers' ],
	#category : 'Tessera-Node-Tests'
}

{ #category : #running }
TesseraNodeServerTest class >> runNode: anAddress home: aHome group: aGroup served: someServed until: aStorage port: aCell [
	"Run a node of one voter and its server in this process, each over connections of its own, the server's port put on aCell, until aStorage's cell says 1."
	| loop its |
	loop := (TesseraNodeLoopTest loopsAt: { anAddress } homes: { aHome } group: aGroup) first.
	its := TesseraNodeServer homes: someServed group: 1 connections: (TesseraTestDeployment connectionsOf: 'node-1' deployment: 'tessera-node').
	its givesEvidence: true.
	its stopWhen: [
		(aStorage at: 1) = 1
			ifTrue: [
				"The server first: who sees the loop's end may end this process (TesseraNodeLoop stop)."
				its stop.
				loop stop.
				true ]
			ifFalse: [ false ] ].
	^ TesseraTestDeployment run: { loop. its } after: [ aCell at: 1 put: (its listenOn: 0) ]
]

{ #category : #helpers }
TesseraNodeServerTest >> attemptOf: aCallerName token: aToken [
	"An attempt under a key of aCallerName, that no home reads."
	| key |
	key := TesseraTce encode: (TesseraRecords keyTimeline: 1 home: 5 caller: aCallerName utf8Encoded session: 9 token: aToken utf8Encoded).
	^ TesseraAttempt key: key binding: #[128] statement: nil attempt: 1
]

{ #category : #helpers }
TesseraNodeServerTest >> linkAs: aMachine [
	"An open link of aMachine, in its role, to the server, opened by passes of both sides; nil where it ends before."
	| connections link |
	connections := TesseraTestDeployment connectionsOf: aMachine deployment: 'tessera-server'.
	callers addLast: connections.
	link := connections
		connectTo: 'node-1' utf8Encoded
		port: server port
		role: (TesseraTestDeployment roleOf: aMachine)
		peerRole: (TesseraTrustRecords replicaOfGroup: 1)
		millis: 2000.
	self passUntil: [ link isOpen or: [ link isClosed ] ].
	^ link isClosed ifTrue: [ nil ] ifFalse: [ link ]
]

{ #category : #helpers }
TesseraNodeServerTest >> next: aLink of: someConnections [
	"What the next answer on aLink says, or the reason of the server's refusal."
	| got |
	got := OrderedCollection new.
	self passUntil: [
		someConnections read: { aLink } do: [ :link :payload | got addLast: payload ].
		got notEmpty ].
	^ [ TesseraWire answerFrom: got first ] on: TesseraFrameError do: [ :e | e return: e messageText ]
]

{ #category : #helpers }
TesseraNodeServerTest >> passUntil: aBlock [
	"The server and the callers take their passes until aBlock holds; fails after 55 s (TesseraTestDeployment until:step:)."
	(TesseraTestDeployment until: aBlock step: [
		TesseraConnections wait: { server connections } , callers asArray millis: 5.
		server pass.
		callers do: [ :each | each step ] ])
			ifFalse: [ self fail: 'not reached: ' , server status printString ]
]

{ #category : #helpers }
TesseraNodeServerTest >> serve [
	"A server, driven by hand, before a replica that keeps what it is handed, of home 5."
	replica := TesseraKeepingReplica spawn.
	server := TesseraNodeServer
		homes: { { replica. { 1. 5. #[7] } } }
		group: 1
		connections: (TesseraTestDeployment connectionsOf: 'node-1' deployment: 'tessera-server').
	server listenOn: 0
]

{ #category : #running }
TesseraNodeServerTest >> setUp [
	callers := OrderedCollection new
]

{ #category : #running }
TesseraNodeServerTest >> tearDown [
	callers do: [ :each | each close ].
	server isNil ifFalse: [ server stop ]
]

{ #category : #tests }
TesseraNodeServerTest >> testACallerCommitsOnceAndReads [
	"The exchange of milestone TM3's first slice, over channels: the session from the identity authority, everything else from the node."
	| authority facts trust configuration address home stop cell served group runner |
	TesseraNodeLoopTest new sleepsInRealTime ifFalse: [ ^ self skip: 'a virtual clock (manytalk test''s reference executor): real-time loops run in the image and under --parallel' ].
	authority := TesseraTestDeployment authorityOf: 'tessera-node' leaseMillis: 4000 homes: 1.
	facts := authority deploymentFactsOf: 1.
	trust := TesseraTestDeployment trustOf: 'node-1' deployment: 'tessera-node'.
	configuration := TesseraNodeMain configurationFromFacts: facts index: 1 root: #TesseraStock classes: #(#TesseraStock) trust: trust.
	address := TesseraNodeAddress node: 1 inbox: TesseraNodeAddress newInbox life: TesseraNodeAddress newLife.
	home := TesseraHome spawnWith: configuration log: address.
	stop := SharedStorage size: 1 initial: 0.
	cell := SharedStorage size: 1 initial: 0.
	served := { { home. { configuration timeline. configuration home. nil } asReadOnlyCopy } asReadOnlyCopy } asReadOnlyCopy.
	group := configuration group.
	runner := self class.
	Task execute: [ runner runNode: address home: home group: group served: served until: stop port: cell ].
	[ | client told statement first again read log |
	  self assert: (TesseraNodeLoopTest new waitUntil: [ (cell at: 1) > 0 ] millis: TesseraTestDeployment patienceMillis) description: 'the server listens'.
	  self assert: (TesseraNodeLoopTest new waitUntil: [ (home request: #openIfLeading) observation value notNil ] millis: TesseraTestDeployment patienceMillis) description: 'the home opened'.
	  client := TesseraNodeClient
		to: 'node-1' utf8Encoded
		port: (cell at: 1)
		role: (TesseraTestDeployment roleOf: 'alice')
		peerRole: (TesseraTrustRecords replicaOfGroup: 1)
		over: (TesseraTestDeployment connectionsOf: 'alice' deployment: 'tessera-node').
	  told := client hello.
	  self assert: (told copyFrom: 1 to: 2) equals: { configuration timeline. configuration home }.
	  self assert: (told at: 3) equals: (home request: #rootReference) observation value oid.
	  statement := authority issueSessionTo: 'alice' utf8Encoded.
	  first := client submit: (TesseraNodeClient attemptFor: told send: #replenish: with: #(2) caller: 'alice' statement: statement token: 't1' attempt: 1).
	  self assert: first isCommitted description: first kind printString.
	  self assert: first result equals: 2.
	  again := client submit: (TesseraNodeClient attemptFor: told send: #replenish: with: #(2) caller: 'alice' statement: statement token: 't1' attempt: 2).
	  self assert: again receipt = first receipt description: 'the retry answers the same receipt (§1.4)'.
	  read := client query: (TesseraNodeClient queryFor: told send: #count with: #()) references: #().
	  self assert: read kind equals: #read.
	  self assert: read result equals: 2.
	  log := client entriesFrom: 1.
	  self assert: (log select: [ :each | each type = #mutationCompletion ]) size equals: 1.
	  self assert: (log anySatisfy: [ :each | each type = #strictObservation ]).
	  client close ]
		ensure: [ stop at: 1 put: 1 ].
	self assert: (TesseraNodeLoopTest new waitUntil: [ (address life at: 1) = 2 ] millis: TesseraTestDeployment patienceMillis) description: 'the node stopped'
]

{ #category : #tests }
TesseraNodeServerTest >> testACallerSpeaksForItselfAlone [
	"§1.4, 'The session's caller, and no other'; and the group's log, which shows every caller's requests, is given only by a server told to give it."
	| alice link |
	self serve.
	link := self linkAs: 'alice'.
	alice := callers last.
	alice write: (TesseraWire submit: (self attemptOf: 'bob' token: 't1')) to: link.
	self assert: (self next: link of: alice) equals: 'the node refused the delivery: a key of another caller'.
	alice write: (TesseraWire lookUp: (self attemptOf: 'bob' token: 't1')) to: link.
	self assert: (self next: link of: alice) equals: 'the node refused the delivery: a key of another caller'.
	alice write: (TesseraWire entriesFrom: 1) to: link.
	self assert: (self next: link of: alice) equals: 'the node refused the delivery: this node gives no evidence'.
	alice write: (TesseraWire delivery: TesseraWire hello toHome: 6) to: link.
	self assert: (self next: link of: alice) equals: 'the node refused the delivery: no replica of home 6 on this node'.
	alice write: #[1 2 3] to: link.
	self assert: (self next: link of: alice) equals: 'the node refused the delivery: a delivery the wire does not know'.
	self assert: (replica request: #keptCount) observation value equals: 0.
	alice write: TesseraWire hello to: link.
	self assert: (self next: link of: alice) equals: { 1. 5. #[7] }
]

{ #category : #tests }
TesseraNodeServerTest >> testADeliveryThatWaitsHoldsUpNobody [
	"Alice's request waits for its home; bob is served meanwhile, and so is alice once the home answered, her second delivery read only then."
	| alice bob first second |
	self serve.
	first := self linkAs: 'alice'.
	alice := callers last.
	second := self linkAs: 'bob'.
	bob := callers last.
	alice write: (TesseraWire submit: (self attemptOf: 'alice' token: 't1')) to: first.
	alice write: (TesseraWire lookUp: (self attemptOf: 'alice' token: 't1')) to: first.
	self passUntil: [ (server status at: 3) = 1 ].
	bob write: TesseraWire hello to: second.
	self assert: (self next: second of: bob) equals: { 1. 5. #[7] }.
	bob write: (TesseraWire submit: (self attemptOf: 'bob' token: 't1')) to: second.
	self passUntil: [ (server status at: 3) = 2 ].
	self assert: (replica request: #keptCount) observation value equals: 2.
	(replica request: #answerNext: with: (TesseraResponse notAdmitted: #QueueFull)) observation value.
	self assert: (self next: first of: alice) text equals: #QueueFull.
	self passUntil: [ (server status at: 3) = 2 ].
	(replica request: #answerNext: with: (TesseraResponse notAdmitted: #Busy)) observation value.
	self assert: (self next: second of: bob) text equals: #Busy.
	(replica request: #answerNext: with: (TesseraResponse unrecorded: 4)) observation value.
	self assert: (self next: first of: alice) kind equals: #unrecorded
]

{ #category : #tests }
TesseraNodeServerTest >> testAHomeThatNeverAnswersIsAnsweredFor [
	"A replica gone with its loop: the caller hears so once the bound is over, and goes on over the same channel; a caller that left is forgotten."
	| alice link |
	self serve.
	server answerMillis: 50 idleMillis: 600000.
	link := self linkAs: 'alice'.
	alice := callers last.
	alice write: (TesseraWire submit: (self attemptOf: 'alice' token: 't1')) to: link.
	self assert: (self next: link of: alice) equals: 'the node refused the delivery: no answer from the home within 50 ms'.
	alice write: TesseraWire hello to: link.
	self assert: (self next: link of: alice) equals: { 1. 5. #[7] }.
	alice write: (TesseraWire submit: (self attemptOf: 'alice' token: 't2')) to: link.
	self passUntil: [ (server status at: 3) = 1 ].
	link close.
	self passUntil: [ (server status at: 3) = 0 ].
	self passUntil: [ (server status at: 2) = 0 ]
]

{ #category : #tests }
TesseraNodeServerTest >> testAnIdleChannelIsClosed [
	| alice link |
	self serve.
	link := self linkAs: 'alice'.
	alice := callers last.
	server answerMillis: 50000 idleMillis: 40.
	alice write: (TesseraWire submit: (self attemptOf: 'alice' token: 't1')) to: link.
	self passUntil: [ (server status at: 3) = 1 ].
	SystemClock sleepMillis: 100.
	server pass.
	self assert: (server status at: 2) = 1 description: 'a caller whose delivery waits is not idle'.
	(replica request: #answerNext: with: (TesseraResponse notAdmitted: #Busy)) observation value.
	self assert: (self next: link of: alice) text equals: #Busy.
	self passUntil: [
		alice read: { link } do: [ :its :payload | self fail: 'nothing was asked' ].
		link isClosed ].
	self assert: (server status at: 2) equals: 0
]

{ #category : #tests }
TesseraNodeServerTest >> testOnlyCallersAreLetIn [
	"§6.5.3: another voter of the group has a door of its own."
	self serve.
	self assert: (self linkAs: 'node-2') isNil.
	self assert: (self linkAs: 'journal') isNil.
	self assert: (self linkAs: 'alice') notNil
]
