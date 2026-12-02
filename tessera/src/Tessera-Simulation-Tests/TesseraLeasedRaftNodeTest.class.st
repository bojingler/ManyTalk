"TesseraRaftNode under fencing mechanism 3 (§6.4.3; TM4's slice 4f2), each voter with a fence (TesseraFenceStub) that a test makes live or not, a restarted voter given a new one, live: every case of TesseraRaftNodeTest holds under live leases, and without a live lease a voter writes nothing and reports nothing — an append, a vote request and a message of a later term go unanswered and change nothing, a follower does not campaign, a leader proposes nothing and steps down in memory so that a leased voter is elected; the record of eligibility follows each validation and is never written without a live lease; after a restart only what the record covers is eligible, and what was durable before becomes eligible when a live lease validates it (T42), a heartbeat's acknowledgment then naming it."
Class {
	#name : #TesseraLeasedRaftNodeTest,
	#superclass : #TesseraRaftNodeTest,
	#instVars : [ 'fences' ],
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #helpers }
TesseraLeasedRaftNodeTest >> lapse: anId [
	(fences at: anId) live: false
]

{ #category : #helpers }
TesseraLeasedRaftNodeTest >> nodeAt: anId incarnation: anIncarnation [
	"A voter with a fence of its own, live, given anew to every incarnation."
	| node |
	node := super nodeAt: anId incarnation: anIncarnation.
	fences isNil ifTrue: [ fences := Dictionary new ].
	fences at: anId put: TesseraFenceStub live.
	node fence: (fences at: anId).
	^ node
]

{ #category : #helpers }
TesseraLeasedRaftNodeTest >> sentBy: anId [
	^ pending select: [ :each | each first = anId ]
]

{ #category : #tests }
TesseraLeasedRaftNodeTest >> testAVoteIsGrantedOnlyAsTheEligibleVote [
	"L1685: a vote is reported granted only once it is eligible; an unleased voter answers no vote request."
	| replies |
	self lapse: 3.
	self timeout: 1.
	replies := pending select: [ :each | (each at: 3) first = #requestVote ].
	self assert: replies size equals: 2.
	self deliverAll.
	self assert: (nodes at: 1) isLeader.
	self assert: ((nodes at: 2) store eligibility at: 4) equals: 1.
	self assert: (nodes at: 3) store eligibility isNil
]

{ #category : #tests }
TesseraLeasedRaftNodeTest >> testAfterARestartOnlyWhatTheRecordCoversIsEligibleUntilValidated [
	"L1686: after a restart a voter treats nothing beyond its record as eligible; T42: bytes durable before become eligible when a later live lease validates them, and an acknowledgment then names them."
	| second extra restarted acks |
	self elect: 1.
	self propose: #[1] at: 1.
	self deliverAll.
	second := nodes at: 2.
	extra := TesseraLogEntry group: 'group-r' utf8Encoded term: second term index: 2 home: 2 type: #mutationCompletion payload: #[2].
	second store append: extra by: 1.
	restarted := self restart: 2.
	self lapse: 2.
	self assert: restarted eligibleIndex equals: 1.
	self assert: restarted store lastIndex equals: 2.
	(fences at: 2) live: true.
	self assert: restarted revalidate.
	self assert: restarted eligibleIndex equals: 2.
	self assert: (restarted store eligibility at: 1) equals: 2.
	acks := OrderedCollection new.
	restarted receive: { #append. restarted term. 1. 2. restarted term. #(). 1 } from: 1 at: time random: random into: acks.
	self assert: (((acks detect: [ :each | each first = #send ]) at: 3) at: 5) equals: 2
]

{ #category : #tests }
TesseraLeasedRaftNodeTest >> testAnUnleasedLeaderProposesNothingAndStepsDown [
	"4f's Q3: a leader without a live lease proposes nothing and steps down in memory, so that a leased voter can be elected (L1703)."
	| first |
	self elect: 1.
	first := nodes at: 1.
	self lapse: 1.
	self assert: (self propose: #[1] at: 1) isNil.
	self timeout: 1.
	self deny: first isLeader.
	self assert: (notices anySatisfy: [ :each | each first = 1 and: [ (each at: 2) = #follower ] ]).
	self elect: 2.
	self assert: (self propose: #[2] at: 2) notNil.
	self deliverAll.
	self assert: (nodes at: 2) commitIndex equals: 1.
	self assert: first store lastIndex equals: 0
]

{ #category : #tests }
TesseraLeasedRaftNodeTest >> testAnUnleasedVoterWritesNothingAndReportsNothing [
	"§6.4.3: a voter whose lease has lapsed neither writes nor reports; the leased majority commits without it."
	| third term |
	self elect: 1.
	third := nodes at: 3.
	term := third term.
	self lapse: 3.
	self propose: #[1] at: 1.
	self deliverAll.
	self assert: (nodes at: 1) commitIndex equals: 1.
	self assert: third store lastIndex equals: 0.
	self timeout: 3.
	self assert: third role equals: #follower.
	self assert: third term equals: term.
	self assert: (self sentBy: 3) isEmpty description: 'an unleased follower does not campaign'.
	third receive: { #requestVote. term + 5. 2. 9. 9 } from: 2 at: time random: random into: OrderedCollection new.
	self assert: third term = term description: 'a later term changes nothing at an unleased voter'
]

{ #category : #tests }
TesseraLeasedRaftNodeTest >> testTheRecordOfEligibilityFollowsTheValidation [
	"L1687: the record is written after the validation it records; without a live lease nothing is written, the record included."
	| second record |
	self elect: 1.
	self propose: #[1] at: 1.
	self deliverAll.
	second := nodes at: 2.
	self assert: second store eligibility equals: { 1. second term. second term. 1 }.
	self assert: (nodes at: 1) store eligibility equals: { 1. second term. second term. 1 }.
	record := second store eligibility.
	self lapse: 2.
	self propose: #[2] at: 1.
	self deliverAll.
	self assert: second store eligibility equals: record.
	self assert: second store lastIndex equals: 1
]
