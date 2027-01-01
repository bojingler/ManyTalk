"What a node's loop does with a home's proposal while its voter leads without a live lease (TesseraNodeLoop pause:reply:, proposePausedInto:; TESSERA §6.4.3, 'A lease whose signer is refused'; TM7's slice 7z): one loop alone, never run, whose voter is the only one of its group and is fenced by a TesseraFenceStub. The test steps the voter with the times it names, so that nothing here waits. TesseraRotatingFleetTest has whole loops under a rotation of the authority's key."
Class {
	#name : #TesseraPausedNodeLoopTest,
	#superclass : #TestCase,
	#instVars : [ 'loop', 'fence', 'random', 'cells' ],
	#category : 'Tessera-Node-Tests'
}

{ #category : #running }
TesseraPausedNodeLoopTest >> setUp [
	fence := TesseraFenceStub live.
	random := TesseraSeededRandom seed: 7.
	cells := OrderedCollection new.
	loop := TesseraNodeLoop
		address: (TesseraNodeAddress node: 1 inbox: TesseraNodeAddress newInbox life: TesseraNodeAddress newLife)
		peers: #()
		group: 'group-p' utf8Encoded
		store: (TesseraFileStore node: 1 disk: TesseraMemoryDisk empty quota: 64 * 1024 * 1024)
		home: nil
		timing: #(150 300 50 64).
	loop raft fence: fence.
	self stepAt: 1000.
	self assert: loop raft isLeader
]

{ #category : #helpers }
TesseraPausedNodeLoopTest >> stepAt: aTime [
	"The voter's part of a pass, at aTime."
	| actions |
	actions := OrderedCollection new.
	loop raft timeout: aTime random: random into: actions.
	loop proposePausedInto: actions.
	loop perform: actions
]

{ #category : #helpers }
TesseraPausedNodeLoopTest >> proposeOf: aHome [
	"A proposal of aHome in the voter's term; answers the cell of its answer."
	^ self proposeOf: aHome term: loop raft term
]

{ #category : #helpers }
TesseraPausedNodeLoopTest >> proposeOf: aHome term: aTermOrNil [
	| cell actions |
	cell := SharedQueue new: 2.
	cells add: cell.
	actions := OrderedCollection new.
	loop propose: { #mutationCompletion. aHome. #[1 2 3]. aTermOrNil } reply: cell reference into: actions.
	loop perform: actions.
	^ cell
]

{ #category : #tests }
TesseraPausedNodeLoopTest >> testAProposalWaitsForTheLease [
	"Two homes propose without a lease: nothing is appended and nobody is answered; under the next lease both entries are appended in the same term, and each home has its own answer, once."
	| term first second answers |
	term := loop raft term.
	fence live: false.
	first := self proposeOf: 1.
	second := self proposeOf: 2.
	self stepAt: 1060.
	self assert: first isEmpty.
	self assert: second isEmpty.
	self assert: loop raft store lastIndex equals: 0.
	fence live: true.
	self stepAt: 1120.
	self stepAt: 1180.
	answers := { first next. second next }.
	self assert: ((answers collect: [ :each | each first ]) asSortedCollection: [ :a :b | a <= b ]) asArray equals: #(1 2) asArray.
	self assert: (answers allSatisfy: [ :each | each last = term ]).
	self assert: loop raft store lastIndex equals: 2.
	self assert: (first isEmpty and: [ second isEmpty ])
]

{ #category : #tests }
TesseraPausedNodeLoopTest >> testARefusedLeaseRequestIsReplaced [
	"TM7's slice 7r: the authority's refusal of the voter's lease request reaches its holder, which asks under a new ID; the refusal of another question does not."
	| authority holder first |
	authority := TesseraAuthority new setDeployment: 'deployment-1' utf8Encoded.
	holder := TesseraLeaseHolder
		machine: 'node-1' utf8Encoded
		group: 1
		servingEpoch: 1
		suite: TesseraOpenSuite open
		credential: authority credentialBytes
		floor: authority floorBytes
		bootNonce: 7.
	loop instVarNamed: 'holder' put: holder.
	first := holder requestDue.
	loop authorityAnswered: { #refused. nil. 'no such home' }.
	holder now: holder nextDueReading.
	self assert: (holder requestDue at: 3) equals: (first at: 3).
	loop authorityAnswered: { #refused. first at: 3. 'granted more than a guard ago' }.
	holder now: holder nextDueReading.
	self deny: (holder requestDue at: 3) = (first at: 3)
]

{ #category : #tests }
TesseraPausedNodeLoopTest >> testAProposalIsLostWhenTheLeaderStepsDown [
	"No lease comes for the shortest election timeout: the voter steps down and the waiting proposal is answered #lost, once, with nothing of it in the log, also under a later lease."
	| cell |
	fence live: false.
	cell := self proposeOf: 1.
	self stepAt: 1060.
	self assert: cell isEmpty.
	self stepAt: 1220.
	self deny: loop raft isLeader.
	self assert: cell next equals: #lost.
	fence live: true.
	self stepAt: 3000.
	self assert: loop raft isLeader.
	self stepAt: 3060.
	self assert: loop raft store lastIndex equals: 0.
	self assert: cell isEmpty
]

{ #category : #tests }
TesseraPausedNodeLoopTest >> testALaterProposalTakesThePlaceOfAWaitingOne [
	"A home has one unresolved entry (§1.2): its second proposal without a lease answers the first #lost, and it alone is appended."
	| first second |
	fence live: false.
	first := self proposeOf: 1.
	second := self proposeOf: 1.
	self assert: first next equals: #lost.
	self assert: second isEmpty.
	fence live: true.
	self stepAt: 1060.
	self stepAt: 1120.
	self assert: second next first equals: 1.
	self assert: loop raft store lastIndex equals: 1.
	self assert: first isEmpty
]

{ #category : #tests }
TesseraPausedNodeLoopTest >> testALaterTermEndsTheWaiting [
	"The lease is back, and before the next pass a message of a later term ends the leadership: the waiting proposal is answered #lost, once, and the passes after it propose nothing."
	| cell actions |
	fence live: false.
	cell := self proposeOf: 1.
	fence live: true.
	actions := OrderedCollection new.
	loop raft receive: { #vote. loop raft term + 1. false } from: 2 at: 1060 random: random into: actions.
	loop perform: actions.
	self deny: loop raft isLeader.
	self assert: cell next equals: #lost.
	self stepAt: 1120.
	self assert: loop raft store lastIndex equals: 0.
	self assert: cell isEmpty
]

{ #category : #tests }
TesseraPausedNodeLoopTest >> testAProposalThatWaitedCountsInItsTermAlone [
	"What a home evaluated as leader of a term waits for the lease as any proposal does, and is appended in that term alone (§2.1): one that names another is answered #lost."
	| own other |
	fence live: false.
	own := self proposeOf: 1 term: loop raft term.
	other := self proposeOf: 2 term: loop raft term + 1.
	self stepAt: 1060.
	self assert: loop raft store lastIndex equals: 0.
	fence live: true.
	self stepAt: 1120.
	self stepAt: 1180.
	self assert: own next asArray equals: { 1. loop raft term }.
	self assert: other next equals: #lost.
	self assert: loop raft store lastIndex equals: 1
]
