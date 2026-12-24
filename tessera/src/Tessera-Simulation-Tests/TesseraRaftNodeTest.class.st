"TesseraRaftNode against Raft as TESSERA §2.1 relies on it, three voters stepped by hand: messages wait in order until delivered (to a node that is not down), timeouts come when a test says. One leader per term; an entry commits once a majority holds it and reaches the followers; a leader without a majority commits nothing; a stale log cannot win an election; a follower's conflicting suffix is replaced by the leader's; an earlier term's entry is not committed by counting alone (§7.8, L2993); a store that fails its checksum silences its node; a restarted voter does not vote twice in a term; a follower that lags behind its peers' compacted logs gets the leader's checkpoint, and a voter restarted over a compacted store starts at its base (TM4's slice 4b2); a voter rebuilt after a damaged entry keeps its term and vote and grants no second vote in its term, and one whose record of its term and vote does not verify is not rebuilt and votes no more under its membership, the other two electing and committing without it (§7.3 L2495, §2.1 L901; TESSERA v1.6, slice 5p). TesseraRaftNodeOverFilesTest runs every case over file stores."
Class {
	#name : #TesseraRaftNodeTest,
	#superclass : #TestCase,
	#instVars : [ 'stores', 'nodes', 'pending', 'notices', 'random', 'time', 'down', 'deaf' ],
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #helpers }
TesseraRaftNodeTest >> deliverAll [
	"Deliver every pending message, and what it causes, in order; a message to or from a node that is down is lost, and one to a node that is deaf."
	[ pending isEmpty ] whileFalse: [ | message |
		message := pending removeFirst.
		((down includes: message first) or: [ (down includes: (message at: 2)) or: [ deaf includes: (message at: 2) ] ]) ifFalse: [ | actions |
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
	down := Set new.
	deaf := Set new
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
	"§7.8's fault (L2993): node 1 holds an entry of term 1 alone; node 2 wins term 2 with node 3 and stops; node 1, which never heard of term 2, loses its campaign for it and wins term 3, and copies the term-1 entry to node 3 — a majority holds it, and it is still not committed until an entry of term 3 is."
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

{ #category : #helpers }
TesseraRaftNodeTest >> rebuild: anId [
	"A stop after a checksum failure and a rebuild from the peers (§2.1, L901): the node crashes, its store as storage kept it (reopenStoreOf:) is rebuilt — its log emptied, its term and vote kept where their record verifies, the rebuild refused (TesseraStoreRefused) where it does not —, and a new incarnation starts over it."
	| incarnation |
	(nodes at: anId) crash.
	self reopenStoreOf: anId.
	(stores at: anId) rebuild.
	incarnation := (stores at: anId) epoch * 100 + time.
	nodes at: anId put: (self nodeAt: anId incarnation: incarnation).
	^ nodes at: anId
]

{ #category : #stores }
TesseraRaftNodeTest >> damageVoteOf: anId [
	"Storage hands back another record of the term and vote of anId's store, which no longer verifies (TesseraMemoryStore damageVote; TesseraRaftNodeOverFilesTest damages both copies on the disk)."
	^ (stores at: anId) damageVote
]

{ #category : #helpers }
TesseraRaftNodeTest >> voteOfTwoForThreeInTermTwo [
	"Node 1 leads term 1 and has an entry acknowledged at every voter; node 3 campaigns in term 2, and node 2 votes for it, every message of the campaign lost but the request to node 2."
	| request |
	self elect: 1.
	self propose: #[1] at: 1.
	self deliverAll.
	self timeout: 3.
	request := pending detect: [ :each | (each at: 2) = 2 ].
	pending removeAll.
	(nodes at: 2) receive: (request at: 3) from: 3 at: time random: random into: OrderedCollection new.
	self assert: (nodes at: 2) term equals: 2.
	self assert: (nodes at: 2) votedFor equals: 3
]

{ #category : #tests }
TesseraRaftNodeTest >> testARebuiltVoterKeepsItsVoteAndGrantsNoSecondInItsTerm [
	"§7.3 L2495, §2.1 L901 (TESSERA v1.6, slice 5p): node 2 votes for node 3 in term 2 (voteOfTwoForThreeInTermTwo); then its acknowledged entry is damaged, and it stops and is rebuilt from its peers, its log emptied. Node 1 asks for its vote in term 2, its log ahead of node 2's empty one: refused, since a rebuild restores the log and state alone, and the rebuilt voter keeps the term and vote whose record verifies."
	| replies |
	self voteOfTwoForThreeInTermTwo.
	self damageEntry: 1 of: (stores at: 2).
	self rebuild: 2.
	self assert: (stores at: 2) lastIndex equals: 0.
	self assert: (nodes at: 2) term equals: 2.
	self assert: (nodes at: 2) votedFor equals: 3.
	replies := OrderedCollection new.
	(nodes at: 2) receive: { #requestVote. 2. 1. (stores at: 1) lastIndex. (stores at: 1) lastTerm } from: 1 at: time random: random into: replies.
	self assert: (replies detect: [ :each | each first = #send ]) last last = false description: 'the rebuilt voter granted a second vote in term 2'
]

{ #category : #tests }
TesseraRaftNodeTest >> testAVoterWhoseVoteRecordFailsIsNotRebuiltAndVotesNoMore [
	"§7.3 L2495, §2.1 L901 (TESSERA v1.6, slice 5p): node 2 votes for node 3 in term 2 (voteOfTwoForThreeInTermTwo); then the record of its term and vote is damaged. Its rebuild is refused (TesseraStoreRefused), its store staying stopped: it may have cast a vote it no longer knows of, so it votes no more under its membership and rejoins only as a new voter, by a change of configuration, which Phase 0 leaves to its operator. Node 1 learns of the later term from node 3's refusal, and the two elect a leader without node 2 and commit."
	| position |
	self voteOfTwoForThreeInTermTwo.
	self damageVoteOf: 2.
	self should: [ self rebuild: 2 ] raise: TesseraStoreRefused.
	self assert: (stores at: 2) isStopped.
	down add: 2.
	self timeout: 1.
	self deliverAll.
	self elect: 3.
	position := self propose: #[2] at: 3.
	self deliverAll.
	self assert: (nodes at: 3) commitIndex equals: position first
]

{ #category : #tests }
TesseraRaftNodeTest >> testALeaderThatHearsNobodyStepsDown [
	"TM7's slice 7m: node 1 leads, and what it is sent is lost while the others hear its heartbeats, which keep them from an election. It steps down in its own term once it has sent the heartbeats of the longest election timeout and one more, and none was answered; the others elect one of them, which commits. One answer in time counts for all that were lost before it."
	| first rounds |
	self elect: 1.
	first := nodes at: 1.
	rounds := first quorumRounds.
	self assert: rounds equals: 7.
	deaf add: 1.
	rounds - 2 timesRepeat: [ self timeout: 1. self deliverAll ].
	self assert: first isLeader.
	deaf remove: 1.
	self timeout: 1.
	self deliverAll.
	deaf add: 1.
	rounds timesRepeat: [ self timeout: 1. self deliverAll ].
	self assert: first isLeader description: 'as many heartbeats as it may send are out, and it judges when the next is due'.
	self timeout: 1.
	self deliverAll.
	self deny: first isLeader.
	self assert: first term equals: 1.
	self assert: (notices includes: #(1 #follower 1)).
	self elect: 2.
	self propose: #[7] at: 2.
	self deliverAll.
	self assert: (nodes at: 2) commitIndex equals: 1
]

{ #category : #tests }
TesseraRaftNodeTest >> testAVoterThatHearsALeaderLeavesAnElectionUnread [
	"TM7's slice 7m: node 3 hears nobody and campaigns, term after term, 100 ticks after each heartbeat. Neither the leader, which a majority answers, nor node 2, which hears it, reads the request: their term stays, and the leader commits. Once node 2 has heard no leader for the shortest election timeout it votes."
	| actions request |
	self elect: 1.
	deaf add: 3.
	3 timesRepeat: [
		self timeout: 1.
		self deliverAll.
		time := time - 900.
		self timeout: 3.
		self deliverAll ].
	self assert: (nodes at: 3) term equals: 4.
	self assert: { (nodes at: 1) term. (nodes at: 2) term } equals: #(1 1).
	self assert: (nodes at: 1) isLeader.
	self propose: #[7] at: 1.
	self deliverAll.
	self assert: (nodes at: 1) commitIndex equals: 1.
	time := time + 10000.
	self timeout: 3.
	request := pending detect: [ :each | (each at: 2) = 2 ].
	pending removeAll.
	actions := OrderedCollection new.
	(nodes at: 2) receive: (request at: 3) from: 3 at: time random: random into: actions.
	self assert: (nodes at: 2) term equals: 5
]

{ #category : #tests }
TesseraRaftNodeTest >> testAVoterThatWasAwayCatchesUpWithoutHeartbeats [
	"A voter that missed 200 entries gets them batch after batch (64 here), each once it acknowledged the one before, within one round of the leader's: before, a batch a heartbeat, in which its vote did not count (slice 7o). The rest, less than a batch, comes with the next round. A voter that is up to date gets one message for one entry."
	| last sent |
	self elect: 1.
	down add: 3.
	1 to: 200 do: [ :each | self propose: #[ 1 2 3 ] at: 1. self deliverAll ].
	last := (stores at: 1) lastIndex.
	self assert: (nodes at: 1) commitIndex equals: last.
	down remove: 3.
	self timeout: 1; deliverAll.
	self assert: last - (stores at: 3) lastIndex < 64.
	self timeout: 1; deliverAll.
	self assert: (stores at: 3) lastIndex equals: last.
	self propose: #[ 4 ] at: 1.
	sent := pending size.
	self assert: sent equals: 2.
	self deliverAll.
	self assert: pending isEmpty.
	self assert: (nodes at: 1) commitIndex equals: last + 1
]
