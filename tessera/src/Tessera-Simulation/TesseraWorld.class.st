"I am the behaviour of the actor that is a simulated deployment's world (the TESSERA session's TM2 world design): simulated time and its events (TesseraEventQueue), the network between the voters — every message an event delivered after a delay the seeded generator draws, lost when its link is cut or its destination is down —, the voters' Raft (TesseraRaftNode, plain objects over their TesseraMemoryStore, which a crash keeps), their timers, and the faults a script schedules (crash, restart, partition, heal). Nothing runs until runUntil:replyTo: says how far: I then take the events due by then in order and answer on the caller's queue when none is left before that time — and, once homes join me, never while one holds the baton, so that a run is a pure function of its script and seed under both executors. start creates the voters; fault:at: schedules a fault; roles and leaders answer what the voters are; log answers what happened, for the reader."
Class {
	#name : #TesseraWorld,
	#superclass : #IdentityObject,
	#instVars : [ 'time', 'events', 'random', 'timing', 'delays', 'group', 'voters', 'stores', 'nodes', 'incarnations', 'groups', 'horizon', 'runReply', 'busy', 'log' ],
	#category : 'Tessera-Simulation'
}

{ #category : #'instance creation' }
TesseraWorld class >> newActorBehaviour: anArray [
	"anArray is { seed. voters. timing. delays }: timing { electionMin. electionMax. heartbeat. batch } and delays { min. max }, in simulated ticks."
	^ self new setSeed: anArray first voters: (anArray at: 2) timing: (anArray at: 3) delays: (anArray at: 4)
]

{ #category : #'instance creation' }
TesseraWorld class >> spawnSeed: aSeed voters: aCount [
	"A world of aCount voters with the port's default timing: elections after 150 to 300 ticks, heartbeats every 50, messages taking 1 to 10."
	^ (Actor spawn: self with: (ActorSpec build: [ :spec |
		spec
			name: 'tessera world';
			arguments: { aSeed. aCount. #(150 300 50 64). #(1 10) } asReadOnlyCopy ])) reference
]

{ #category : #running }
TesseraWorld >> boot: aNode [
	"A voter's process starts over its store: a new incarnation, a follower with an election deadline."
	| incarnation node actions |
	incarnation := (incarnations at: aNode ifAbsent: [ 0 ]) + 1.
	incarnations at: aNode put: incarnation.
	node := TesseraRaftNode id: aNode peers: (voters reject: [ :each | each = aNode ]) group: group store: (stores at: aNode) incarnation: incarnation timing: timing.
	nodes at: aNode put: node.
	actions := OrderedCollection new.
	node start: time random: random into: actions.
	self perform: actions from: aNode
]

{ #category : #network }
TesseraWorld >> canReach: aNode from: anotherNode [
	"Whether a message passes: both ends up and, under a partition, in one group."
	((self isUp: aNode) and: [ self isUp: anotherNode ]) ifFalse: [ ^ false ].
	groups ifNil: [ ^ true ].
	^ groups anySatisfy: [ :each | (each includes: aNode) and: [ each includes: anotherNode ] ]
]

{ #category : #faults }
TesseraWorld >> crash: aNode [
	"The voter's process ends: its store keeps what it acknowledged."
	(nodes at: aNode ifAbsent: [ nil ]) ifNotNil: [ :node | node crash ].
	nodes removeKey: aNode ifAbsent: [ nil ]
]

{ #category : #network }
TesseraWorld >> deliver: anEvent [
	"A message between voters, lost when its link is cut or its destination down when it arrives."
	| from to actions |
	from := anEvent at: 2.
	to := anEvent at: 3.
	(self canReach: to from: from) ifFalse: [ ^ self ].
	actions := OrderedCollection new.
	(nodes at: to) receive: (anEvent at: 4) from: from at: time random: random into: actions.
	self perform: actions from: to
]

{ #category : #faults }
TesseraWorld >> fault: aFault at: aTime [
	"Schedule a fault: { #crash. node }, { #restart. node }, { #partition. groups }, { #heal }."
	^ events add: { #fault. aFault } at: aTime
]

{ #category : #events }
TesseraWorld >> fire: anEvent [
	"A voter's timer, for the incarnation that set it."
	| node actions |
	node := nodes at: (anEvent at: 2) ifAbsent: [ nil ].
	(node notNil and: [ (incarnations at: (anEvent at: 2)) = (anEvent at: 3) ]) ifFalse: [ ^ self ].
	actions := OrderedCollection new.
	node timeout: time random: random into: actions.
	self perform: actions from: (anEvent at: 2)
]

{ #category : #events }
TesseraWorld >> handle: anEvent [
	anEvent first = #net ifTrue: [ ^ self deliver: anEvent ].
	anEvent first = #timer ifTrue: [ ^ self fire: anEvent ].
	anEvent first = #fault ifTrue: [ ^ self inject: anEvent last ].
	^ log add: { time. #unknownEvent. anEvent }
]

{ #category : #faults }
TesseraWorld >> inject: aFault [
	log add: { time. #fault } , aFault.
	aFault first = #crash ifTrue: [ ^ self crash: (aFault at: 2) ].
	aFault first = #restart ifTrue: [ ^ self boot: (aFault at: 2) ].
	aFault first = #partition ifTrue: [ ^ groups := aFault at: 2 ].
	aFault first = #heal ifTrue: [ ^ groups := nil ]
]

{ #category : #network }
TesseraWorld >> isUp: aNode [
	^ (nodes at: aNode ifAbsent: [ nil ]) notNil
]

{ #category : #inspecting }
TesseraWorld >> leaders [
	"The voters that are up and lead, with their terms."
	^ ((voters select: [ :each | (self isUp: each) and: [ (nodes at: each) isLeader ] ]) collect: [ :each | { each. (nodes at: each) term } asReadOnlyCopy ]) asArray asReadOnlyCopy
]

{ #category : #inspecting }
TesseraWorld >> log [
	"What happened, for the reader: { time. node. notice... } and { time. #fault... }, read-only."
	^ (log collect: [ :each | each asReadOnlyCopy ]) asArray asReadOnlyCopy
]

{ #category : #inspecting }
TesseraWorld >> now [
	^ time
]

{ #category : #events }
TesseraWorld >> perform: someActions from: aNode [
	"What a voter asks for: messages on the network, timers, and notices for the log."
	someActions do: [ :each |
		each first = #send ifTrue: [ self schedule: { #net. aNode. each at: 2. each at: 3 } after: (delays first + (random nextBelow: delays last - delays first + 1)) ].
		each first = #timer ifTrue: [ events add: { #timer. aNode. incarnations at: aNode } at: (each at: 2) ].
		(#(#leader #follower #committed #stopped) includes: each first) ifTrue: [ log add: { time. aNode } , each ] ]
]

{ #category : #running }
TesseraWorld >> pump [
	"Take the due events in order while nobody holds the baton; once none is due by the horizon, the time is the horizon and the run is answered on the asker's queue (a SharedReference it handed over, read as a SharedQueue)."
	runReply ifNil: [ ^ self ].
	[ busy isNil and: [ events nextTime notNil and: [ events nextTime <= horizon ] ] ] whileTrue: [ | next |
		next := events next.
		time := next first.
		self handle: next last ].
	busy isNil ifTrue: [ | reply |
		time := horizon.
		reply := runReply.
		runReply := nil.
		(SharedQueue on: reply) nextPut: #done ]
]

{ #category : #inspecting }
TesseraWorld >> roles [
	"{ node. role. term. commitIndex. lastIndex } of every voter that is up, as read-only Arrays, which cross to the asker."
	^ ((voters select: [ :each | self isUp: each ]) collect: [ :each | | node |
		node := nodes at: each.
		{ each. node role. node term. node commitIndex. node store lastIndex } asReadOnlyCopy ]) asArray asReadOnlyCopy
]

{ #category : #running }
TesseraWorld >> runUntil: aTime replyTo: aQueue [
	"Run the events due by aTime, then answer #done on aQueue."
	horizon := aTime.
	runReply := aQueue.
	self pump
]

{ #category : #events }
TesseraWorld >> schedule: anEvent after: aDelay [
	^ events add: anEvent at: time + aDelay
]

{ #category : #initialization }
TesseraWorld >> setSeed: aSeed voters: aCount timing: aTiming delays: someDelays [
	time := 0.
	events := TesseraEventQueue new.
	random := TesseraSeededRandom seed: aSeed.
	timing := aTiming.
	delays := someDelays.
	group := 'group-sim' utf8Encoded.
	voters := (1 to: aCount) asArray.
	stores := Dictionary new.
	nodes := Dictionary new.
	incarnations := Dictionary new.
	groups := nil.
	horizon := 0.
	runReply := nil.
	busy := nil.
	log := OrderedCollection new
]

{ #category : #running }
TesseraWorld >> start [
	"Create the voters over fresh stores and start them; answer how many."
	voters do: [ :each |
		stores at: each put: (TesseraMemoryStore node: each quota: 64 * 1024 * 1024).
		self boot: each ].
	^ voters size
]
