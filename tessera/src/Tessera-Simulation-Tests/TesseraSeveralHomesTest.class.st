"Two homes in one simulated group of three (TESSERA §1.1.2: a group hosts several homes; TM5's slice 5a2, T50): setUp opens the case's home as every group case does, then a second home of its own (second, its root secondRoot and a stand-in of it secondTarget) in the same group. Each voter then runs a replica of each home, named { node. home } in the world (TesseraWorld replicaOf:home:); both homes' entries share the one log, and each replica applies its own home's. The cases: each home commits its own requests and its replicas agree, home by home, while the two states differ; a home open already is refused; a voter's crash ends both its replicas, the next leader serves both homes, and the voter's restart brings both back by replay; a voter's store compacts its log only through a cut every home's copy covers (§5.1, L1003), so that one home's inclusion record drops nothing while the other has no copy, and the later home's record then compacts through the earlier one's cut (TesseraMemoryStore compactThrough:home:by:); and a follower down meanwhile installs both homes' copies from the leader's snapshot, each of its replicas starting again from its home's copy."
Class {
	#name : #TesseraSeveralHomesTest,
	#superclass : #TesseraGroupCase,
	#instVars : [ 'second', 'secondRoot', 'secondTarget' ],
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #running }
TesseraSeveralHomesTest >> configure: aConfiguration [
	"Checkpoints qualify as in TesseraCheckpointTest."
	^ aConfiguration withTicksOf: 6400000 rateBound: 101 / 100
]

{ #category : #helpers }
TesseraSeveralHomesTest >> countOf: aHome at: aNode [
	"The stock's count at aHome's root, by a strict query through aNode's replica."
	| replies oid |
	oid := aHome = second home ifTrue: [ secondRoot oid ] ifFalse: [ root oid ].
	replies := SharedQueue new: 4.
	(world request: #invoke:operation:node:home:at:replyTo: withArguments: { TesseraTce encode: (TesseraRecords queryReceiver: (TesseraQualifiedReference timeline: 1 oid: oid) operation: (TesseraRecords sendOperation: #count) arguments: #() declared: #()). #query:. aNode. aHome. self now. replies reference } asReadOnlyCopy) observation value.
	self runFor: 3000.
	^ replies next result
]

{ #category : #helpers }
TesseraSeveralHomesTest >> digestsOf: aHome [
	"The state digest of every live replica of aHome (asked while no run is under way)."
	^ ((self ask: #roles) collect: [ :each | ((world request: #homeOf:home: withArguments: { each first. aHome } asReadOnlyCopy) observation value request: #stateDigest) observation value ]) asArray
]

{ #category : #helpers }
TesseraSeveralHomesTest >> replicaOf: aHome at: aNode [
	^ (world request: #homeOf:home: withArguments: { aNode. aHome } asReadOnlyCopy) observation value
]

{ #category : #running }
TesseraSeveralHomesTest >> setUp [
	super setUp.
	second := self newHomeConfiguration.
	secondRoot := self openHome: second.
	secondTarget := RemoteStandIn for: (Smalltalk at: self rootClass) oid: secondRoot oid timeline: 1
]

{ #category : #helpers }
TesseraSeveralHomesTest >> submit: aSelector with: someArguments token: aToken to: aHome at: aNode [
	"Alice's first attempt of aSelector at aHome's root, delivered to aNode's replica of it; the response the caller received, or nil."
	| replies stand |
	stand := aHome = second home ifTrue: [ secondTarget ] ifFalse: [ target ].
	replies := SharedQueue new: 4.
	(world request: #invoke:operation:node:home:at:replyTo: withArguments: { Tessera attemptOn: stand requestId: (alice requestId: aToken) send: aSelector withArguments: someArguments attempt: 1. #submit:. aNode. aHome. self now. replies reference } asReadOnlyCopy) observation value.
	self runFor: 3000.
	replies size = 0 ifTrue: [ ^ nil ].
	^ replies next
]

{ #category : #tests }
TesseraSeveralHomesTest >> testACrashEndsBothReplicasAndARestartReplaysBoth [
	"A voter's crash ends its replica of each home; the next leader serves both homes, and the restarted voter's two replicas catch up by replay, each to its home's state."
	| first next |
	first := self leader.
	self assert: (self submit: #replenish: with: #(2) token: 'one' to: second home at: first) isCommitted.
	self fault: { #crash. first } asReadOnlyCopy.
	self runFor: 1000.
	self assert: (self replicaOf: configuration home at: first) isNil.
	self assert: (self replicaOf: second home at: first) isNil.
	next := self leader.
	self deny: next = first.
	self assert: (self submit: #replenish: with: #(4) token: 'two' to: second home at: next) isCommitted.
	self assert: (self submit: #replenish: with: #(1) token: 'three' to: configuration home at: next) isCommitted.
	self fault: { #restart. first } asReadOnlyCopy.
	self runFor: 3000.
	self assert: (self ask: #roles) size equals: 3.
	self assert: (self digestsOf: configuration home) asSet size = 1 description: 'the first home''s restarted replica caught up'.
	self assert: (self digestsOf: second home) asSet size = 1 description: 'the second home''s restarted replica caught up'.
	self assert: (self countOf: second home at: next) equals: 6
]

{ #category : #tests }
TesseraSeveralHomesTest >> testAHomeOpenAlreadyIsRefused [
	| opened |
	opened := SharedQueue new: 4.
	world send: #openHome:replyTo: withArguments: { second. opened reference } asReadOnlyCopy.
	self runFor: self openTicks.
	self assert: opened next equals: #alreadyOpen.
	self assert: (self ask: #homesOpen) size equals: 2
]

{ #category : #tests }
TesseraSeveralHomesTest >> testALogIsCompactedOnlyThroughWhatEveryHomesCopyCovers [
	"§5.1, L1003: the first home's checkpoint qualifies and its inclusion record commits, but no store drops its prefix while it holds no copy of the second home; once the second home's checkpoint qualifies too, the stores compact through the cut both copies cover, and both homes go on."
	| leader |
	leader := self leader.
	self assert: (self submit: #replenish: with: #(3) token: 'one' to: configuration home at: leader) isCommitted.
	self assert: (self submit: #replenish: with: #(5) token: 'two' to: second home at: leader) isCommitted.
	(world request: #checkpoint:home:at: withArguments: { leader. configuration home. self now } asReadOnlyCopy) observation value.
	self runFor: 3000.
	self assert: (self countOf: #checkpointControl) >= 2 description: 'the first home''s checkpoint and its inclusion record committed'.
	self assert: (self bases allSatisfy: [ :each | (each at: 2) = 0 ]) description: 'no store compacted while the second home has no copy'.
	(world request: #checkpoint:home:at: withArguments: { leader. second home. self now } asReadOnlyCopy) observation value.
	self runFor: 3000.
	self assert: (self bases count: [ :each | (each at: 2) > 0 ]) >= 2 description: 'two voters at least dropped their prefix once both homes'' copies covered it'.
	self assert: (self submit: #replenish: with: #(1) token: 'three' to: configuration home at: self leader) isCommitted.
	self assert: (self submit: #replenish: with: #(1) token: 'four' to: second home at: self leader) isCommitted.
	self runFor: 1000.
	self assert: (self digestsOf: configuration home) asSet size equals: 1.
	self assert: (self digestsOf: second home) asSet size equals: 1
]

{ #category : #tests }
TesseraSeveralHomesTest >> testEachHomeCommitsItsOwnAndItsReplicasAgree [
	"Both homes open in the one group; a request to each commits at its own root, both homes' entries share the one log, and every replica of a home applies the same prefix of it (§2.2), the two homes' states apart."
	| leader one two firstDigests secondDigests |
	leader := self leader.
	self assert: (self ask: #homesOpen) equals: { configuration home. second home }.
	one := self submit: #replenish: with: #(3) token: 'one' to: configuration home at: leader.
	two := self submit: #replenish: with: #(5) token: 'two' to: second home at: leader.
	self assert: one isCommitted.
	self assert: one result equals: 3.
	self assert: two isCommitted.
	self assert: two result equals: 5.
	self assert: (self countOf: configuration home at: leader) equals: 3.
	self assert: (self countOf: second home at: leader) equals: 5.
	self assert: ((self ask: #committedLog) collect: [ :each | each home ]) asSet size equals: 2.
	self runFor: 1000.
	firstDigests := self digestsOf: configuration home.
	secondDigests := self digestsOf: second home.
	self assert: firstDigests size equals: 3.
	self assert: secondDigests size equals: 3.
	self assert: firstDigests asSet size = 1 description: 'the first home''s replicas agree'.
	self assert: secondDigests asSet size = 1 description: 'the second home''s replicas agree'.
	self deny: firstDigests first = secondDigests first
]

{ #category : #tests }
TesseraSeveralHomesTest >> testAFollowerDownWhileBothHomesCompactInstallsBothCopies [
	"A follower down while the two others commit more and compact through both homes' copies lacks entries no log holds any more: the leader's snapshot carries both homes' copies (TM5's slice 5a1), the follower installs them together, each of its two replicas starts again from its home's copy, and both homes go on."
	| leader follower |
	leader := self leader.
	self assert: (self submit: #replenish: with: #(3) token: 'one' to: configuration home at: leader) isCommitted.
	self assert: (self submit: #replenish: with: #(5) token: 'two' to: second home at: leader) isCommitted.
	follower := #(1 2 3) detect: [ :each | each ~= leader ].
	self fault: { #crash. follower } asReadOnlyCopy.
	self runFor: 500.
	self assert: (self submit: #replenish: with: #(2) token: 'more-one' to: configuration home at: self leader) isCommitted.
	self assert: (self submit: #replenish: with: #(2) token: 'more-two' to: second home at: self leader) isCommitted.
	(world request: #checkpoint:home:at: withArguments: { self leader. configuration home. self now } asReadOnlyCopy) observation value.
	self runFor: 3000.
	(world request: #checkpoint:home:at: withArguments: { self leader. second home. self now } asReadOnlyCopy) observation value.
	self runFor: 3000.
	self assert: ((self bases reject: [ :each | each first = follower ]) allSatisfy: [ :each | (each at: 2) > 0 ]) description: 'the two voters that are up dropped their prefix'.
	self fault: { #restart. follower } asReadOnlyCopy.
	self runFor: 3000.
	self assert: ((self ask: #log) anySatisfy: [ :each | (each includes: #installed) and: [ (each at: 2) = follower ] ]) description: 'the follower installed the leader''s checkpoints'.
	self assert: ((self ask: #log) count: [ :each | (each includes: #restored) and: [ (each at: 2) = follower ] ]) >= 2 description: 'each of its replicas started from its home''s copy'.
	self assert: (self submit: #replenish: with: #(1) token: 'three' to: configuration home at: self leader) isCommitted.
	self assert: (self submit: #replenish: with: #(1) token: 'four' to: second home at: self leader) isCommitted.
	self runFor: 1000.
	self assert: (self digestsOf: configuration home) asSet size equals: 1.
	self assert: (self digestsOf: second home) asSet size equals: 1.
	self assert: (self digestsOf: second home) size equals: 3.
	self assert: (self countOf: second home at: self leader) equals: 8
]

{ #category : #tests }
TesseraSeveralHomesTest >> testTheDirectoryRecordsBothHomesAndTheAuthorityResolvesTheirObjects [
	"§1.1.2's three steps for each home (TM5's slice 5a3): the identity authority issued its ID and ranges, the directory recorded it in the group at placement generation 1, the group committed its creation; the authority's range reservations resolve each root to its home (homeOfOid:). A configuration of another group is not opened here."
	| homeId other |
	self assert: ((self ask: #directory) collect: [ :each | each asArray ]) asArray equals: { { configuration home. 'group-sim' utf8Encoded. 1 }. { second home. 'group-sim' utf8Encoded. 1 } }.
	self assert: (authority request: #homeOfOid: with: root oid) observation value equals: configuration home.
	self assert: (authority request: #homeOfOid: with: secondRoot oid) observation value equals: second home.
	homeId := (authority request: #createHome) observation value.
	other := TesseraHomeConfiguration
		home: homeId
		timeline: 1
		group: 'group-other' utf8Encoded
		root: self rootClass
		classes: self classNames
		serials: (authority request: #reserveOidsFor:incarnation: with: homeId with: 1) observation value
		effects: (authority request: #reserveEffectIdsFor:incarnation: with: homeId with: 1) observation value
		manifest: second manifest
		credential: second credential
		floor: second floor.
	self assert: (self openHome: other) equals: #otherGroup.
	self assert: (self ask: #directory) size equals: 2
]

{ #category : #tests }
TesseraSeveralHomesTest >> testTheHistoryOfVersionThreeNamesEveryHome [
	"TM5's slice 5a4: a run of two homes is written in the history format's version 3 (historyLinesOfVersion:; historyLines writes version 5 since slice 5q) — the header lists both homes in the order they opened, each with its operation specification, initial state and first reservations; each invocation names the home it is addressed to; each entry names its home and that home's revision; each home's creation is a placementControl entry, homeCreate (§2.1), where version 2 writes an installation."
	| lines invocation |
	self assert: (self submit: #replenish: with: #(3) token: 'one' to: configuration home at: self leader) isCommitted.
	self assert: (self submit: #replenish: with: #(5) token: 'two' to: second home at: self leader) isCommitted.
	lines := self historyLinesOfVersion: 3.
	self assert: (lines first includesSubstring: '"version":3').
	self assert: (lines first includesSubstring: '"homes":[{"home":' , configuration home printString , ',"operations":"stock-1","initial":{"count":0},"oids":[').
	self assert: (lines first includesSubstring: '},{"home":' , second home printString , ',"operations":"stock-1","initial":{"count":0},"oids":[').
	self deny: (lines first includesSubstring: '"operations":"stock-1","timeline"') description: 'no home of its own in the header'.
	invocation := lines detect: [ :each | (each includesSubstring: '"kind":"invoke"') and: [ each includesSubstring: '"token":"two"' ] ].
	self assert: (invocation includesSubstring: ',"home":' , second home printString , '}').
	self assert: (invocation includesSubstring: '"declared":[]').
	self assert: ((lines select: [ :each | each includesSubstring: '"kind":"invoke"' ]) allSatisfy: [ :each | { configuration home. second home } anySatisfy: [ :home | each includesSubstring: ',"home":' , home printString , '}' ] ]).
	{ configuration home. second home } do: [ :home |
		self assert: (lines anySatisfy: [ :each | (each includesSubstring: '"home":' , home printString , ',"type":"placementControl"') and: [ each includesSubstring: '"record":{"control":"homeCreate","root":' ] ]) description: 'each home''s creation' ].
	self assert: (lines anySatisfy: [ :each | each includesSubstring: '"home":' , second home printString , ',"type":"mutationCompletion","revision":3' ]) description: 'the second home''s revision, its own'.
	self deny: (lines anySatisfy: [ :each | each includesSubstring: '"type":"installation"' ]).
	self assert: ((self historyLinesOfVersion: 2) anySatisfy: [ :each | each includesSubstring: '"type":"installation"' ]) description: 'version 2 as before'
]
