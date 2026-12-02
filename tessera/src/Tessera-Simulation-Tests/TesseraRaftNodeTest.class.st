"TesseraRaftNode against Raft as TESSERA §2.1 relies on it, three voters stepped by hand: messages wait in order until delivered (to a node that is not down), timeouts come when a test says. One leader per term; an entry commits once a majority holds it and reaches the followers; a leader without a majority commits nothing; a stale log cannot win an election; a follower's conflicting suffix is replaced by the leader's; an earlier term's entry is not committed by counting alone (§7.8, L2956); a store that fails its checksum silences its node; a restarted voter does not vote twice in a term; a follower that lags behind its peers' compacted logs gets the leader's checkpoint, and a voter restarted over a compacted store starts at its base (TM4's slice 4b2)."
Class {
	#name : #TesseraRaftNodeTest,
	#superclass : #TestCase,
	#instVars : [ 'stores', 'nodes', 'pending', 'notices', 'random', 'time', 'down' ],
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #helpers }
TesseraRaftNodeTest >> deliverAll [
	"Deliver every pending message, and what it causes, in order; a message to or from a node that is down is lost."
	[ pending isEmpty ] whileFalse: [ | message |
		message := pending removeFirst.
		((down includes: message first) or: [ down includes: (message at: 2) ]) ifFalse: [ | actions |
			actions := OrderedCollection new.
			(nodes at: (message at: 2)) receive: (message at: 3) from: message first at: time random: random into: actions.
			self dispatch: actions from: (message at: 2) ] ]
]

{ #category : #helpers }
TesseraRaftNodeTest >> dispatch: someActions from: anId [
	someActions do: [ :each |
		each first = #send
			ifTrue: [ pending add: { anId. each at: 2. each at: 3 } ]
			ifFalse: [ notices add: { anId } , each ] ]
]

{ #category : #helpers }
TesseraRaftNodeTest >> elect: anId [
	self timeout: anId.
	self deliverAll.
	self assert: (nodes at: anId) isLeader
]

{ #category : #helpers }
TesseraRaftNodeTest >> nodeAt: anId incarnation: anIncarnation [
	^ TesseraRaftNode id: anId peers: ((1 to: 3) reject: [ :each | each = anId ]) group: 'group-r' utf8Encoded store: (stores at: anId) incarnation: anIncarnation timing: #(150 300 50 64)
]

{ #category : #helpers }
TesseraRaftNodeTest >> propose: someBytes at: anId [
	| actions position |
	actions := OrderedCollection new.
	position := (nodes at: anId) propose: #mutationCompletion home: 2 payload: someBytes into: actions.
	self dispatch: actions from: anId.
	^ position
]

{ #category : #helpers }
TesseraRaftNodeTest >> restart: anId [
	"A crash and a restart over the node's store: a new incarnation, a follower, over the store as storage kept it (reopenStoreOf:)."
	| incarnation |
	(nodes at: anId) crash.
	self reopenStoreOf: anId.
	incarnation := (stores at: anId) epoch * 100 + time.
	nodes at: anId put: (self nodeAt: anId incarnation: incarnation).
	^ nodes at: anId
]

{ #category : #running }
TesseraRaftNodeTest >> setUp [
	stores := ((1 to: 3) collect: [ :i | self newStoreFor: i ]) asArray.
	nodes := ((1 to: 3) collect: [ :i | self nodeAt: i incarnation: 1 ]) asOrderedCollection.
	pending := OrderedCollection new.
	notices := OrderedCollection new.
	random := TesseraSeededRandom seed: 7.
	time := 0.
	down := Set new
]

{ #category : #tests }
TesseraRaftNodeTest >> testAFollowersConflictingSuffixIsReplaced [
	self elect: 1.
	down addAll: #(2 3).
	self propose: #[11] at: 1.
	self propose: #[12] at: 1.
	self deliverAll.
	down removeAll; add: 1.
	self restart: 1.
	self elect: 2.
	self propose: #[21] at: 2.
	self deliverAll.
	self assert: (nodes at: 2) commitIndex equals: 1.
	down removeAll.
	self timeout: 2.
	self deliverAll.
	self timeout: 2.
	self deliverAll.
	self assert: (nodes at: 1) store lastIndex equals: 1.
	self assert: ((nodes at: 1) store entryAt: 1) payload equals: #[21].
	self assert: (nodes at: 1) commitIndex equals: 1
]

{ #category : #tests }
TesseraRaftNodeTest >> testALeaderWithoutAMajorityCommitsNothing [
	self elect: 1.
	down addAll: #(2 3).
	self propose: #[1] at: 1.
	self deliverAll.
	self assert: (nodes at: 1) commitIndex equals: 0.
	down removeAll.
	self timeout: 1.
	self deliverAll.
	self assert: (nodes at: 1) commitIndex equals: 1
]

{ #category : #tests }
TesseraRaftNodeTest >> testARestartedVoterVotesOnceInATerm [
	"Node 2 votes for node 1 in term 1, its reply lost; it crashes and restarts over its store; node 3, which never heard of node 1's campaign, asks for its vote in term 1: refused, since the vote it cast is in its store."
	| first second replies |
	self timeout: 1.
	first := pending detect: [ :each | (each at: 2) = 2 ].
	pending removeAll.
	(nodes at: 2) receive: (first at: 3) from: 1 at: time random: random into: OrderedCollection new.
	self assert: (nodes at: 2) votedFor equals: 1.
	self restart: 2.
	self timeout: 3.
	self assert: (nodes at: 3) term equals: 1.
	second := pending detect: [ :each | (each at: 2) = 2 ].
	pending removeAll.
	replies := OrderedCollection new.
	(nodes at: 2) receive: (second at: 3) from: 3 at: time random: random into: replies.
	self assert: (replies detect: [ :each | each first = #send ]) last last = false description: 'the vote of term 1 went to node 1, before the restart'
]

{ #category : #tests }
TesseraRaftNodeTest >> testAStaleLogCannotWinAnElection [
	self elect: 1.
	down add: 3.
	self propose: #[1] at: 1.
	self deliverAll.
	self assert: (nodes at: 1) commitIndex equals: 1.
	down remove: 3; add: 1.
	self timeout: 3.
	self deliverAll.
	self deny: (nodes at: 3) isLeader description: 'node 2 holds the committed entry node 3 lacks'.
	self elect: 2.
	self assert: (nodes at: 2) store lastIndex equals: 1
]

{ #category : #tests }
TesseraRaftNodeTest >> testAStoreThatFailsItsChecksumSilencesItsNode [
	self elect: 1.
	self propose: #[1] at: 1.
	self deliverAll.
	self damageEntry: 1 of: (stores at: 2).
	self propose: #[2] at: 1.
	self deliverAll.
	self assert: (nodes at: 2) isStopped.
	self assert: (notices includes: #(2 #stopped)).
	pending removeAll.
	self timeout: 2.
	self assert: pending isEmpty description: 'a stopped node sends nothing'
]

{ #category : #tests }
TesseraRaftNodeTest >> testAnEarlierTermsEntryIsNotCommittedByCountingAlone [
	"§7.8's fault (L2956): node 1 holds an entry of term 1 alone; node 2 wins term 2 with node 3 and stops; node 1, which never heard of term 2, loses its campaign for it and wins term 3, and copies the term-1 entry to node 3 — a majority holds it, and it is still not committed until an entry of term 3 is."
	self elect: 1.
	down addAll: #(2 3).
	self propose: #[11] at: 1.
	self deliverAll.
	down removeAll; add: 1.
	self elect: 2.
	down removeAll; add: 2.
	self timeout: 1.
	self deliverAll.
	self deny: (nodes at: 1) isLeader description: 'node 3 voted in term 2 already'.
	self elect: 1.
	self assert: (nodes at: 1) term equals: 3.
	self timeout: 1.
	self deliverAll.
	self assert: (nodes at: 3) store lastIndex equals: 1.
	self assert: (nodes at: 1) commitIndex = 0 description: 'a majority holds the term-1 entry, and that alone commits nothing'.
	self propose: #[31] at: 1.
	self deliverAll.
	self assert: (nodes at: 1) commitIndex = 2 description: 'committed with the entry of its own term'
]

{ #category : #tests }
TesseraRaftNodeTest >> testAnElectionMakesOneLeaderOfItsTerm [
	self elect: 1.
	self assert: (nodes at: 1) term equals: 1.
	self assert: ((nodes at: 2) role = #follower and: [ (nodes at: 3) role = #follower ]).
	self assert: ((nodes at: 2) leader = 1 and: [ (nodes at: 3) leader = 1 ]).
	self assert: (notices includes: #(1 #leader 1))
]

{ #category : #tests }
TesseraRaftNodeTest >> testAnEntryCommitsOnAMajorityAndReachesTheFollowers [
	self elect: 1.
	self assert: (self propose: #[1 2] at: 1) equals: #(1 1).
	self deliverAll.
	self assert: (nodes at: 1) commitIndex equals: 1.
	self timeout: 1.
	self deliverAll.
	self assert: ((nodes collect: [ :each | each commitIndex ]) asArray) equals: #(1 1 1).
	self assert: ((nodes collect: [ :each | (each committedEntriesFrom: 1) first payload ]) asArray) equals: { #[1 2]. #[1 2]. #[1 2] }
]

{ #category : #helpers }
TesseraRaftNodeTest >> timeout: anId [
	| actions |
	time := time + 1000.
	actions := OrderedCollection new.
	(nodes at: anId) timeout: time random: random into: actions.
	self dispatch: actions from: anId
]

{ #category : #stores }
TesseraRaftNodeTest >> newStoreFor: aNode [
	"The store of aNode's voter: in memory here; TesseraRaftNodeOverFilesTest gives each node a file store."
	^ TesseraMemoryStore node: aNode quota: 1000000
]

{ #category : #stores }
TesseraRaftNodeTest >> reopenStoreOf: anId [
	"After a crash, the store as storage kept it: a memory store is the same object."
	^ stores at: anId
]

{ #category : #stores }
TesseraRaftNodeTest >> damageEntry: anIndex of: aStore [
	"Storage hands back other bytes for the acknowledged entry anIndex of aStore."
	^ aStore damageEntry: anIndex payload: #[9]
]

{ #category : #tests }
TesseraRaftNodeTest >> testALaggingFollowerGetsTheLeadersCheckpoint [
	"TM4's slice 4b2: a follower that was down while the others compacted their logs through a checkpoint's cut lacks entries no log holds; the leader sends it its checkpoint (#snapshot), the follower's store takes it as its copy and its log begins after the cut, its commit index reaches the cut, and the entries after it follow. A voter restarted over a compacted store starts with its commit index at the base."
	self elect: 1.
	down add: 3.
	1 to: 6 do: [ :i | self propose: (ByteArray withAll: { i }) at: 1 ].
	self deliverAll.
	self assert: (nodes at: 1) commitIndex equals: 6.
	#(1 2) do: [ :each |
		(stores at: each) putCheckpoint: #[1 2 3] home: 2 cut: 4 by: 1.
		self assert: ((stores at: each) compactThrough: 4 by: 1) equals: 4 ].
	down remove: 3.
	self timeout: 1.
	self deliverAll.
	self assert: (notices anySatisfy: [ :each | each first = 3 and: [ (each at: 2) = #installed and: [ (each at: 3) = 4 ] ] ]) description: 'the follower installed the leader''s checkpoint'.
	self timeout: 1.
	self deliverAll.
	self assert: (stores at: 3) base equals: 4.
	self assert: (stores at: 3) checkpointBytes equals: #[1 2 3].
	self assert: (stores at: 3) lastIndex equals: 6.
	self assert: ((stores at: 3) entryAt: 6) payload equals: #[6].
	self assert: (nodes at: 3) commitIndex equals: 6.
	self restart: 1.
	self assert: (nodes at: 1) commitIndex equals: 4.
	self assert: (nodes at: 1) store lastIndex equals: 6
]
