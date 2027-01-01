"TesseraRaftNode against Raft as TESSERA §2.1 relies on it, three voters stepped by hand: messages wait in order until delivered (to a node that is not down), timeouts come when a test says. One leader per term; an entry commits once a majority holds it and reaches the followers; a leader without a majority commits nothing; a stale log cannot win an election; a follower's conflicting suffix is replaced by the leader's; an earlier term's entry is not committed by counting alone (§7.8, L2997); a store that fails its checksum silences its node; a restarted voter does not vote twice in a term; a follower that lags behind its peers' compacted logs gets the leader's checkpoint, and a voter restarted over a compacted store starts at its base (TM4's slice 4b2); a voter rebuilt after a damaged entry keeps its term and vote and grants no second vote in its term, and one whose record of its term and vote does not verify is not rebuilt and votes no more under its membership, the other two electing and committing without it (§7.3 L2499, §2.1 L904; TESSERA v1.6, slice 5p). TesseraRaftNodeOverFilesTest runs every case over file stores."
Class {
	#name : #TesseraRaftNodeTest,
	#superclass : #TestCase,
	#instVars : [ 'stores', 'nodes', 'pending', 'notices', 'random', 'time', 'down', 'deaf', 'led' ],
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
	"Send what the voter asks for, and keep its notices. Whoever leads says so, and says when it leads no more: on that its owner tells every home that its waiting entry is lost (TesseraNodeLoop perform:)."
	| said does |
	someActions do: [ :each |
		each first = #send
			ifTrue: [ pending add: { anId. each at: 2. each at: 3 } ]
			ifFalse: [
				notices add: { anId } , each.
				each first = #leader ifTrue: [ led at: anId put: (each at: 2) ].
				(#(#follower #stopped) includes: each first) ifTrue: [ led removeKey: anId ifAbsent: [ nil ] ] ] ].
	said := led at: anId ifAbsent: [ nil ].
	does := (nodes at: anId) isLeader ifTrue: [ (nodes at: anId) term ] ifFalse: [ nil ].
	self assert: said = does description: 'voter ' , anId printString , ' said that it leads term ' , said printString , ', and leads ' , does printString
]

{ #category : #helpers }
TesseraRaftNodeTest >> elect: anId [
	self stand: anId.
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
	led removeKey: anId ifAbsent: [ nil ].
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
	deaf := Set new.
	led := Dictionary new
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
	self stand: 1.
	first := pending detect: [ :each | (each at: 2) = 2 ].
	pending removeAll.
	(nodes at: 2) receive: (first at: 3) from: 1 at: time random: random into: OrderedCollection new.
	self assert: (nodes at: 2) votedFor equals: 1.
	self restart: 2.
	second := { 3. 2. { #requestVote. 1. 3. 0. 0 } }.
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
	self assert: (notices includes: #(2 #stopped) asArray).
	pending removeAll.
	self timeout: 2.
	self assert: pending isEmpty description: 'a stopped node sends nothing'
]

{ #category : #tests }
TesseraRaftNodeTest >> testAnEarlierTermsEntryIsNotCommittedByCountingAlone [
	"§7.8's fault (L2997): node 1 holds an entry of term 1 alone; node 2 wins term 2 with node 3 and stops; node 1, which never heard of term 2, loses its campaign for it and wins term 3, and copies the term-1 entry to node 3 — a majority holds it, and it is still not committed until an entry of term 3 is."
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
	self assert: (notices includes: #(1 #leader 1) asArray)
]

{ #category : #tests }
TesseraRaftNodeTest >> testAnEntryCommitsOnAMajorityAndReachesTheFollowers [
	self elect: 1.
	self assert: (self propose: #[1 2] at: 1) equals: #(1 1) asArray.
	self deliverAll.
	self assert: (nodes at: 1) commitIndex equals: 1.
	self timeout: 1.
	self deliverAll.
	self assert: ((nodes collect: [ :each | each commitIndex ]) asArray) equals: #(1 1 1) asArray.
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
	"A stop after a checksum failure and a rebuild from the peers (§2.1, L904): the node crashes, its store as storage kept it (reopenStoreOf:) is rebuilt — its log emptied, its term and vote kept where their record verifies, the rebuild refused (TesseraStoreRefused) where it does not —, and a new incarnation starts over it."
	| incarnation |
	(nodes at: anId) crash.
	led removeKey: anId ifAbsent: [ nil ].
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
	self stand: 3.
	request := pending detect: [ :each | (each at: 2) = 2 ].
	pending removeAll.
	(nodes at: 2) receive: (request at: 3) from: 3 at: time random: random into: OrderedCollection new.
	self assert: (nodes at: 2) term equals: 2.
	self assert: (nodes at: 2) votedFor equals: 3
]

{ #category : #tests }
TesseraRaftNodeTest >> testARebuiltVoterKeepsItsVoteAndGrantsNoSecondInItsTerm [
	"§7.3 L2499, §2.1 L904 (TESSERA v1.6, slice 5p): node 2 votes for node 3 in term 2 (voteOfTwoForThreeInTermTwo); then its acknowledged entry is damaged, and it stops and is rebuilt from its peers, its log emptied. Node 1 asks for its vote in term 2, its log ahead of node 2's empty one: refused, since a rebuild restores the log and state alone, and the rebuilt voter keeps the term and vote whose record verifies."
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
	"§7.3 L2499, §2.1 L904 (TESSERA v1.6, slice 5p): node 2 votes for node 3 in term 2 (voteOfTwoForThreeInTermTwo); then the record of its term and vote is damaged. Its rebuild is refused (TesseraStoreRefused), its store staying stopped: it may have cast a vote it no longer knows of, so it votes no more under its membership and rejoins only as a new voter, by a change of configuration, which Phase 0 leaves to its operator. Node 1 learns of the later term from node 3's refusal, and the two elect a leader without node 2 and commit."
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
	self assert: (notices includes: #(1 #follower 1) asArray).
	self elect: 2.
	self propose: #[7] at: 2.
	self deliverAll.
	self assert: (nodes at: 2) commitIndex equals: 1
]

{ #category : #tests }
TesseraRaftNodeTest >> testAVoterThatHearsALeaderLeavesAnElectionUnread [
	"TM7's slices 7m and 7p: node 3 hears nobody, and asks whether it would be elected, 100 ticks after each heartbeat. Neither the leader, which a majority answers, nor node 2, which hears it, reads the question, nor a request for a vote in a later term: every term stays, node 3's too, and the leader commits. Once node 2 has heard no leader for the shortest election timeout it says yes, and votes."
	| actions |
	self elect: 1.
	deaf add: 3.
	3 timesRepeat: [
		self timeout: 1.
		self deliverAll.
		time := time - 900.
		self timeout: 3.
		self assert: (pending allSatisfy: [ :each | (each at: 3) first = #preVote ]).
		self assert: pending size equals: 2.
		self deliverAll.
		self assert: pending isEmpty ].
	actions := OrderedCollection new.
	#(1 2) do: [ :each | (nodes at: each) receive: { #requestVote. 9. 3. 0. 0 } from: 3 at: time random: random into: actions ].
	self assert: actions isEmpty.
	self assert: ((nodes collect: [ :each | each term ]) asArray) equals: #(1 1 1) asArray.
	self assert: (nodes at: 1) isLeader.
	self propose: #[7] at: 1.
	self deliverAll.
	self assert: (nodes at: 1) commitIndex equals: 1.
	deaf remove: 3.
	self timeout: 1.
	self deliverAll.
	down add: 1.
	self elect: 3.
	self assert: (nodes at: 3) term equals: 2.
	self assert: (nodes at: 2) votedFor equals: 3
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

{ #category : #helpers }
TesseraRaftNodeTest >> stand: anId [
	"The election deadline of anId passes, and its question whether it would be elected is answered (#preVote, #preVoted; slice 7p), other messages waiting; what it sends then, the requests for votes where a majority would vote for it, waits too."
	| var asked |
	self timeout: anId.
	asked := self takeQuestions.
	[ asked isEmpty ] whileFalse: [
		asked do: [ :message |
			((down includes: message first) or: [ (down includes: (message at: 2)) or: [ deaf includes: (message at: 2) ] ]) ifFalse: [ | actions |
				actions := OrderedCollection new.
				(nodes at: (message at: 2)) receive: (message at: 3) from: message first at: time random: random into: actions.
				self dispatch: actions from: (message at: 2) ] ].
		asked := self takeQuestions ]
]

{ #category : #helpers }
TesseraRaftNodeTest >> takeQuestions [
	"The waiting messages of a vote before the vote, which I take out."
	| asked |
	asked := (pending select: [ :each | #(#preVote #preVoted) includes: (each at: 3) first ]) asArray.
	pending := pending reject: [ :each | #(#preVote #preVoted) includes: (each at: 3) first ].
	^ asked
]

{ #category : #tests }
TesseraRaftNodeTest >> testAVoterThatWasAwayDeposesNobody [
	"TM7's slice 7p: node 3 is cut off for ten election timeouts and comes back. Its term is the group's still, so that it takes the leader's next heartbeat, and the leader stays; before, it had raised its term each time, and its refusal deposed the leader."
	self elect: 1.
	down add: 3.
	10 timesRepeat: [
		self timeout: 3.
		self timeout: 1.
		self deliverAll ].
	self propose: #[7] at: 1.
	self deliverAll.
	down remove: 3.
	2 timesRepeat: [ self timeout: 1. self deliverAll ].
	self assert: ((nodes collect: [ :each | each term ]) asArray) equals: #(1 1 1) asArray.
	self assert: (nodes at: 1) isLeader.
	self assert: (nodes at: 3) leader equals: 1.
	self assert: (nodes at: 3) commitIndex equals: 1
]

{ #category : #tests }
TesseraRaftNodeTest >> testACandidateThatIsElectedLateKeepsItsTerm [
	"A slow machine: node 1 stands in term 1 and its deadline passes before the votes come, so it asks who would vote for it in term 2. Then the votes make it the leader of term 1, and after that comes the yes for term 2. A leader wants no election: it had campaigned, and led no more without a word, so that a home whose entry waited never heard that it was lost, and answered nobody again (staging_across_homes, 2026-12-31)."
	| votes answers position |
	self stand: 1.
	votes := pending asArray.
	pending removeAll.
	self timeout: 1.
	self assert: ((pending collect: [ :each | (each at: 3) first ]) asArray) equals: #(#preVote #preVote) asArray.
	2 timesRepeat: [ self deliverOne: 1 lost: false ].
	answers := pending asArray.
	self assert: ((answers collect: [ :each | (each at: 3) asArray ]) allSatisfy: [ :each | each first = #preVoted and: [ (each at: 4) = 2 and: [ each at: 5 ] ] ]).
	pending removeAll.
	pending addAll: votes.
	2 timesRepeat: [ self deliverOne: 1 lost: false ].
	self deliverOne: 1 lost: false.
	self assert: (nodes at: 1) isLeader.
	position := self propose: #[7] at: 1.
	self assert: position asArray equals: #(1 1) asArray.
	pending addAll: answers.
	self deliverAll.
	self assert: { (nodes at: 1) isLeader. (nodes at: 1) term. (nodes at: 1) commitIndex } equals: #(true 1 1) asArray
]

{ #category : #tests }
TesseraRaftNodeTest >> testAnAnswerToAnEarlierQuestionCountsForNothing [
	"The vote before the vote: an answer about another term than the next, one that says no, and one that comes when nothing is asked, begin no election; one yes does. A no of a later term brings that term, which the next question goes beyond."
	| third answer |
	third := nodes at: 3.
	answer := [ :message | third receive: message from: (message at: 3) at: time random: random into: OrderedCollection new ].
	answer value: #(#preVoted 0 2 1 true).
	self assert: third term equals: 0.
	self timeout: 3.
	self assert: ((pending collect: [ :each | each at: 3 ]) asArray) equals: { #(#preVote 1 3 0 0) asArray. #(#preVote 1 3 0 0) asArray }.
	answer value: #(#preVoted 0 2 2 true); value: #(#preVoted 0 2 1 false).
	self assert: { third role. third term } equals: #(#follower 0) asArray.
	answer value: #(#preVoted 4 1 1 false).
	self assert: { third role. third term } equals: #(#follower 4) asArray.
	answer value: #(#preVoted 0 2 1 true).
	self assert: third role equals: #follower.
	pending removeAll.
	self timeout: 3.
	self assert: (pending first at: 3) equals: #(#preVote 5 3 0 0) asArray.
	answer value: #(#preVoted 0 2 5 true).
	self assert: { third role. third term. third votedFor } equals: #(#candidate 5 3) asArray
]

{ #category : #tests }
TesseraRaftNodeTest >> testOneCheckpointAtATimeIsOnItsWay [
	"TM7's slice 7p: node 3 lacks what the logs no longer hold, and what is sent to it takes long. The leader's checkpoint goes once, and then again after the heartbeats of the longest election timeout, 7 here, and after twice as many more, or much later where losses are told (roundsOfFurtherCopies); the rounds between, and an entry proposed, send it no copy, and each heartbeat something that it takes. Where the checkpoint was lost it goes with the next heartbeat. Once node 3 has acknowledged it, the entries follow."
	| var sent copies |
	self elect: 1.
	down add: 3.
	1 to: 6 do: [ :i | self propose: (ByteArray withAll: { i }) at: 1 ].
	self deliverAll.
	#(1 2) do: [ :each |
		(stores at: each) putCheckpoint: #[1 2 3] home: 2 cut: 4 by: 1.
		(stores at: each) compactThrough: 4 by: 1 ].
	down remove: 3.
	self timeout: 1.
	self deliverAllBut: 3.
	self letThreeRefuse.
	self assert: ((self takeSentTo: 3) collect: [ :each | each first ]) asArray equals: #(#snapshot) asArray.
	copies := ((1 to: 25) collect: [ :round |
		self timeout: 1.
		round = 3 ifTrue: [ self propose: #[7] at: 1 ].
		self deliverAllBut: 3.
		sent := self takeSentTo: 3.
		self assert: sent size equals: 1.
		sent first first = #append ifTrue: [ self assert: sent first equals: #(#append 1 1 0 0 #() 0) asArray ].
		sent first first ]) asArray.
	self assert: ((1 to: 25) select: [ :round | (copies at: round) = #snapshot ]) asArray equals: self roundsOfFurtherCopies.
	(nodes at: 1) checkpointLostTo: 3.
	self timeout: 1.
	self assert: ((self takeSentTo: 3) collect: [ :each | each first ]) asArray equals: #(#snapshot) asArray.
	(nodes at: 1) checkpointLostTo: 3.
	3 timesRepeat: [ self timeout: 1. self deliverAll ].
	self assert: (stores at: 3) base equals: 4.
	self assert: (nodes at: 3) commitIndex equals: 7.
	self assert: ((nodes collect: [ :each | each term ]) asArray) equals: #(1 1 1) asArray
]

{ #category : #helpers }
TesseraRaftNodeTest >> deliverAllBut: anId [
	"deliverAll, what is sent to anId waiting."
	| held |
	held := OrderedCollection new.
	[ pending isEmpty ] whileFalse: [
		held addAll: (pending select: [ :each | (each at: 2) = anId ]).
		pending := pending reject: [ :each | (each at: 2) = anId ].
		pending isEmpty ifFalse: [ | message actions |
			message := pending removeFirst.
			actions := OrderedCollection new.
			(nodes at: (message at: 2)) receive: (message at: 3) from: message first at: time random: random into: actions.
			self dispatch: actions from: (message at: 2) ] ].
	pending addAll: held
]

{ #category : #helpers }
TesseraRaftNodeTest >> takeSentTo: anId [
	"The messages that wait for anId, which I take out."
	| sent |
	sent := ((pending select: [ :each | (each at: 2) = anId ]) collect: [ :each | each at: 3 ]) asArray.
	pending := pending reject: [ :each | (each at: 2) = anId ].
	^ sent
]

{ #category : #helpers }
TesseraRaftNodeTest >> letThreeRefuse [
	"The leader knows what node 3 lacks: it has not acknowledged it."
	^ self
]

{ #category : #helpers }
TesseraRaftNodeTest >> roundsOfFurtherCopies [
	"Of the 25 heartbeats after a checkpoint went that nobody acknowledges, those with which it goes again."
	^ #(7 21) asArray
]

{ #category : #'tests - rebuilding' }
TesseraRaftNodeTest >> testARebuiltVoterVotesForNobodyBeforeItHoldsWhatItAcknowledged [
	"§2.1 L904: node 1's entry is committed with node 2 while node 3 is away. Node 2's copy is damaged, it is rebuilt, and node 1 ends before node 2 has caught up. Node 3 never had the entry: node 2 votes for it no more than node 1 can, and stands for no election itself. Once node 1 is back, node 2 gets the entry again and votes."
	self elect: 1.
	down add: 3.
	self propose: #[7 7 7] at: 1.
	self deliverAll.
	self assert: (nodes at: 1) commitIndex equals: 1.
	self damageEntry: 1 of: (stores at: 2).
	self rebuild: 2.
	self assert: (stores at: 2) isRestoring.
	down remove: 3; add: 1.
	self timeout: 3.
	self deliverAll.
	self deny: (nodes at: 3) isLeader description: 'a leader without the committed entry'.
	self timeout: 2.
	self deliverAll.
	self deny: (nodes at: 2) isLeader.
	down remove: 1.
	self timeout: 1.
	self deliverAll.
	self timeout: 1.
	self deliverAll.
	self deny: (stores at: 2) isRestoring.
	self assert: ((stores at: 2) entryAt: 1) payload equals: #[7 7 7]
]

{ #category : #'tests - rebuilding' }
TesseraRaftNodeTest >> testAnAnswerFromBeforeTheRebuildEndsNoRestoration [
	"The leader's last index counts only where the answer names the epoch of this rebuild: one from an earlier rebuild, still under way, may name an end before entries that the voter acknowledged since."
	| node actions |
	self elect: 1.
	self propose: #[1] at: 1.
	self deliverAll.
	self rebuild: 2.
	node := nodes at: 2.
	actions := OrderedCollection new.
	node receive: { #append. node term. 1. 0. 0. #(). 0 } from: 1 at: time random: random into: actions.
	self assert: (actions last at: 3) equals: { #restoring. node term. 2. 1 }.
	node receive: { #restoreThrough. node term. 1. 0. 0 } from: 1 at: time random: random into: actions.
	node receive: { #restoreThrough. node term. 3. 1. 0 } from: 3 at: time random: random into: actions.
	node receive: { #append. node term. 1. 0. 0. #(). 0 } from: 1 at: time random: random into: actions.
	self assert: (stores at: 2) isRestoring description: 'an answer of another epoch, or of a voter that does not lead, says nothing'.
	node receive: { #restoreThrough. node term. 1. 1. 0 } from: 1 at: time random: random into: actions.
	node receive: { #append. node term. 1. 0. 0. #(). 0 } from: 1 at: time random: random into: actions.
	self deny: (stores at: 2) isRestoring
]

{ #category : #'tests - schedules' }
TesseraRaftNodeTest >> testNoScheduleWithARebuildLosesACommittedEntry [
	"Random schedules within the fault budget (§2.1): messages arrive in any order or are lost, voters stand for election, stop and start again, compact their logs, and one voter at a time is rebuilt. Whatever one voter ever had as committed, no other ever has otherwise, and every leader holds it; and once all are up and the messages arrive, the group commits again and every voter votes. Without the rule that a rebuilt voter votes for nobody at first, 24 of the first 180 schedules lose an entry."
	| rebuilds |
	rebuilds := (1 to: self schedules) inject: 0 into: [ :sum :seed |
		self setUp.
		sum + (self runSchedule: seed steps: self scheduleSteps) ].
	self assert: rebuilds >= self schedules description: 'only ' , rebuilds printString , ' rebuilds in all'
]

{ #category : #'tests - schedules' }
TesseraRaftNodeTest >> schedules [
	^ 6
]

{ #category : #'tests - schedules' }
TesseraRaftNodeTest >> scheduleSteps [
	^ 250
]

{ #category : #'tests - schedules' }
TesseraRaftNodeTest >> runSchedule: aSeed steps: aCount [
	"One schedule of testNoScheduleWithARebuildLosesACommittedEntry; answers how many voters were rebuilt in it."
	| dice committed incarnations var rebuilds noted |
	dice := TesseraSeededRandom seed: aSeed.
	committed := Dictionary new.
	incarnations := Dictionary new.
	(1 to: 3) do: [ :id | incarnations at: id put: 1 ].
	rebuilds := 0.
	noted := [ :id | incarnations at: id put: (stores at: id) epoch * 100 + time ].
	1 to: aCount do: [ :step | | id act |
		id := (dice nextBelow: 3) + 1.
		act := dice nextBelow: 100.
		(act < 60 and: [ pending notEmpty ]) ifTrue: [ self deliverOne: (dice nextBelow: pending size) + 1 lost: (dice nextBelow: 10) = 0 ].
		(act >= 60 and: [ act < 72 and: [ (down includes: id) not ] ]) ifTrue: [ self timeout: id ].
		(act >= 72 and: [ act < 86 and: [ (down includes: id) not ] ]) ifTrue: [ self propose: (ByteArray withAll: { aSeed \\ 256. step }) at: id ].
		(act >= 86 and: [ act < 90 and: [ down isEmpty ] ]) ifTrue: [ down add: id ].
		(act >= 90 and: [ act < 94 and: [ down includes: id ] ]) ifTrue: [
			down remove: id.
			self restart: id.
			noted value: id ].
		(act >= 94 and: [ act < 97 and: [ ((1 to: 3) reject: [ :each | each = id ]) allSatisfy: [ :each | (stores at: each) isRestoring not ] ] ]) ifTrue: [
			down remove: id ifAbsent: [ nil ].
			self rebuild: id.
			noted value: id.
			rebuilds := rebuilds + 1 ].
		(act >= 97 and: [ (down includes: id) not and: [ (nodes at: id) commitIndex > (stores at: id) base ] ]) ifTrue: [
			(stores at: id) putCheckpoint: #[1 2 3] home: 2 cut: (nodes at: id) commitIndex by: (incarnations at: id).
			(stores at: id) compactThrough: (nodes at: id) commitIndex by: (incarnations at: id) ].
		step \\ 10 = 0 ifTrue: [ self check: committed seed: aSeed step: step ] ].
	down copy do: [ :id |
		down remove: id.
		self restart: id ].
	1 to: 40 do: [ :round |
		self timeout: round \\ 3 + 1.
		self deliverAll.
		(1 to: 3) do: [ :id | (nodes at: id) isLeader ifTrue: [ self propose: #[1] at: id ] ].
		self deliverAll.
		self check: committed seed: aSeed step: aCount + round ].
	self assert: (stores noneSatisfy: [ :each | each isRestoring ]) description: 'seed ' , aSeed printString , ': a rebuilt voter never votes again'.
	self assert: (nodes anySatisfy: [ :each | each commitIndex > ((committed keys inject: 0 into: [ :x :y | x max: y ]) - 60) ]).
	^ rebuilds
]

{ #category : #'tests - schedules' }
TesseraRaftNodeTest >> deliverOne: anIndex lost: aBoolean [
	| message actions |
	message := pending at: anIndex.
	pending removeIndex: anIndex.
	(aBoolean or: [ (down includes: message first) or: [ down includes: (message at: 2) ] ]) ifTrue: [ ^ self ].
	actions := OrderedCollection new.
	(nodes at: (message at: 2)) receive: (message at: 3) from: message first at: time random: random into: actions.
	self dispatch: actions from: (message at: 2)
]

{ #category : #'tests - schedules' }
TesseraRaftNodeTest >> check: committed seed: aSeed step: aStep [
	"Enter in committed, { term. payload } by index, what each voter has as committed, which has to agree with what is there; and each leader of the latest term holds all of it that its log did not let go."
	| latest |
	(1 to: 3) do: [ :id | | node store |
		node := nodes at: id.
		store := stores at: id.
		(down includes: id) ifFalse: [
			store base + 1 to: node commitIndex do: [ :index | | entry held |
				entry := { (store entryAt: index) term. (store entryAt: index) payload }.
				held := committed at: index ifAbsent: [ committed at: index put: entry ].
				self assert: held = entry description: 'seed ' , aSeed printString , ', step ' , aStep printString , ': voter ' , id printString , ' has another entry ' , index printString , ' committed' ] ] ].
	latest := ((1 to: 3) collect: [ :id | (nodes at: id) term ]) inject: 0 into: [ :x :y | x max: y ].
	(1 to: 3) do: [ :id | | store |
		store := stores at: id.
		((down includes: id) not and: [ (nodes at: id) isLeader and: [ (nodes at: id) term = latest ] ]) ifTrue: [
			committed keysAndValuesDo: [ :index :entry |
				index > store base ifTrue: [
					self assert: (index <= store lastIndex and: [ (store termAt: index) = entry first ]) description: 'seed ' , aSeed printString , ', step ' , aStep printString , ': the leader ' , id printString , ' lacks the committed entry ' , index printString ] ] ] ]
]

{ #category : #tests }
TesseraRaftNodeTest >> testAProposalOfAnotherTermIsNotAppended [
	"Node 1 leads term 1, loses the lead to node 2, and leads term 3: what its home made ready in term 1 rests on a log that node 2 has written in since (§2.1)."
	| propose |
	propose := [ :term | | actions position |
		actions := OrderedCollection new.
		position := (nodes at: 1) propose: #mutationCompletion home: 2 payload: #[9] term: term into: actions.
		self dispatch: actions from: 1.
		position ].
	self elect: 1.
	self assert: (propose value: 1) asArray equals: #(1 1) asArray.
	self deliverAll.
	self elect: 2.
	self propose: #[2] at: 2.
	self deliverAll.
	self elect: 1.
	self assert: (nodes at: 1) term equals: 3.
	self assert: (propose value: 1) isNil.
	self assert: (propose value: 2) isNil.
	self assert: (nodes at: 1) store lastIndex equals: 2.
	self assert: (propose value: 3) asArray equals: #(3 3) asArray.
	self assert: (propose value: nil) isNil.
	self assert: (nodes at: 1) store lastIndex equals: 3
]

{ #category : #tests }
TesseraRaftNodeTest >> testAStoppedVoterTakesNoProposal [
	"A voter that has stopped leads nobody: it answers nil, and does not ask its store for the term, which may have stopped it."
	| node |
	self elect: 1.
	node := nodes at: 1.
	node stopInto: OrderedCollection new.
	self damageVoteOf: 1.
	self assert: node role equals: #stopped.
	self assert: (node propose: #noOp home: 1 payload: #[1] term: 1 into: OrderedCollection new) isNil
]
