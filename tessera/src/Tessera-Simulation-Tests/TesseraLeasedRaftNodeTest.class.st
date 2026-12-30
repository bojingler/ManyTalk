"TesseraRaftNode under fencing mechanism 3 (§6.4.3; TM4's slice 4f2), each voter with a fence (TesseraFenceStub) that a test makes live or not, a restarted voter given a new one, live: every case of TesseraRaftNodeTest holds under live leases, and without a live lease a voter writes nothing and reports nothing — an append, a vote request and a message of a later term go unanswered and change nothing, a follower does not campaign, a leader proposes nothing, sends nothing and hears nothing, goes on in its term under its next lease, and steps down in memory where that takes the shortest election timeout, so that a leased voter is elected; the record of eligibility follows each validation and is never written without a live lease; after a restart only what the record covers is eligible, and what was durable before becomes eligible when a live lease validates it (T42), a heartbeat's acknowledgment then naming it."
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
	"L1695: a vote is reported granted only once it is eligible; an unleased voter answers no vote request."
	| replies |
	self lapse: 3.
	self stand: 1.
	replies := pending select: [ :each | (each at: 3) first = #requestVote ].
	self assert: replies size equals: 2.
	self deliverAll.
	self assert: (nodes at: 1) isLeader.
	self assert: ((nodes at: 2) store eligibility at: 4) equals: 1.
	self assert: (nodes at: 3) store eligibility isNil
]

{ #category : #tests }
TesseraLeasedRaftNodeTest >> testAfterARestartOnlyWhatTheRecordCoversIsEligibleUntilValidated [
	"L1696: after a restart a voter treats nothing beyond its record as eligible; T42: bytes durable before become eligible when a later live lease validates them, and an acknowledgment then names them."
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
	"4f's Q3: a leader without a live lease proposes nothing, and steps down in memory once it was without one for the shortest election timeout, so that a leased voter can be elected (L1713)."
	| first |
	self elect: 1.
	first := nodes at: 1.
	self lapse: 1.
	self assert: (self propose: #[1] at: 1) isNil.
	self timeout: 1 after: 60.
	self assert: first isPaused.
	self timeout: 1 after: 100.
	self assert: first isLeader.
	self timeout: 1 after: 50.
	self deny: first isLeader.
	self assert: (self sentBy: 1) isEmpty description: 'a leader without a lease sends nothing'.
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
	"L1697: the record is written after the validation it records; without a live lease nothing is written, the record included."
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

{ #category : #tests }
TesseraLeasedRaftNodeTest >> testEveryValidationIsToldToTheFence [
	"TM4's slice 4f3: a voter tells its fence of every validation with what it made eligible, for a world's oracle; without a live lease it validates nothing and tells nothing."
	| second told |
	self elect: 1.
	self propose: #[1] at: 1.
	self deliverAll.
	second := nodes at: 2.
	self assert: (fences at: 2) validations notEmpty.
	self assert: (fences at: 2) validations last equals: second store eligibility.
	told := (fences at: 2) validations size.
	self lapse: 2.
	self propose: #[2] at: 1.
	self deliverAll.
	self assert: (fences at: 2) validations size equals: told
]

{ #category : #tests }
TesseraLeasedRaftNodeTest >> testATruncationLowersTheEligibleIndex [
	"L1696: a truncation lowers what is eligible, so that the entry written in place of a truncated one is not reported before it is validated, also when the validation after the write fails (a deferred one, 4f's Q10)."
	| second extra replacement acks |
	self elect: 1.
	self propose: #[1] at: 1.
	self deliverAll.
	second := nodes at: 2.
	extra := TesseraLogEntry group: 'group-r' utf8Encoded term: second term index: 2 home: 2 type: #mutationCompletion payload: #[2].
	second store append: extra by: 1.
	self assert: second revalidate.
	self assert: second eligibleIndex equals: 2.
	second deferValidation: true.
	replacement := TesseraLogEntry group: 'group-r' utf8Encoded term: second term + 1 index: 2 home: 2 type: #mutationCompletion payload: #[3].
	acks := OrderedCollection new.
	second receive: { #append. second term + 1. 3. 1. second term. { replacement }. 1 } from: 3 at: time random: random into: acks.
	self assert: (second store termAt: 2) equals: replacement term.
	self assert: second eligibleIndex equals: 1.
	self assert: (((acks detect: [ :each | each first = #send ]) at: 3) at: 5) equals: 1
]

{ #category : #tests }
TesseraLeasedRaftNodeTest >> testADeferredValidationReportsNothingBeyondTheEligible [
	"4f's Q10; L2710–L2712: while a voter's validation is deferred it still writes, but reports nothing beyond what was eligible before: the append is not acknowledged, so the leader does not commit by it, a heartbeat finds nothing more to report, and a vote is not granted; once it validates again, the next acknowledgment names the entry."
	| second third var acks votes |
	self elect: 1.
	second := nodes at: 2.
	third := nodes at: 3.
	second deferValidation: true.
	third deferValidation: true.
	self propose: #[1] at: 1.
	self deliverAll.
	self assert: second store lastIndex equals: 1.
	self assert: second eligibleIndex equals: 0.
	self assert: (nodes at: 1) commitIndex equals: 0.
	acks := OrderedCollection new.
	second receive: { #append. second term. 1. 1. second term. #(). 0 } from: 1 at: time random: random into: acks.
	self assert: (((acks detect: [ :each | each first = #send ]) at: 3) at: 5) equals: 0.
	votes := OrderedCollection new.
	time := time + 1000.
	third receive: { #requestVote. third term + 1. 2. 1. second term } from: 2 at: time random: random into: votes.
	self deny: (((votes detect: [ :each | each first = #send ]) at: 3) at: 4) description: 'no vote is granted while it cannot be validated'.
	second deferValidation: false.
	self assert: second revalidate.
	self assert: second eligibleIndex equals: 1.
	acks := OrderedCollection new.
	second receive: { #append. second term. 1. 1. second term. #(). 0 } from: 1 at: time random: random into: acks.
	self assert: (((acks detect: [ :each | each first = #send ]) at: 3) at: 5) equals: 1
]

{ #category : #helpers }
TesseraLeasedRaftNodeTest >> timeout: anId after: aSpan [
	"timeout:, the time moved on by aSpan and not by a second."
	time := time + aSpan - 1000.
	self timeout: anId
]

{ #category : #tests }
TesseraLeasedRaftNodeTest >> testALeaderGoesOnInItsTermUnderItsNextLease [
	"§6.4.3, 'A lease whose signer is refused': every voter loses its lease at once and has another a moment later. The leader neither steps down nor sends meanwhile; its next heartbeat goes out under the new lease, and it commits in the same term."
	| first term |
	self elect: 1.
	first := nodes at: 1.
	term := first term.
	self propose: #[1] at: 1.
	self deliverAll.
	#(1 2 3) do: [ :each | self lapse: each ].
	2 timesRepeat: [
		self timeout: 1 after: 60.
		self assert: first isPaused.
		self assert: pending isEmpty ].
	self assert: (self propose: #[2] at: 1) isNil.
	#(1 2 3) do: [ :each | (fences at: each) live: true ].
	self timeout: 1 after: 60.
	self deny: first isPaused.
	self deny: pending isEmpty.
	self deliverAll.
	self assert: (self propose: #[2] at: 1) equals: { 2. term }.
	self deliverAll.
	self assert: first commitIndex equals: 2.
	self deny: (notices anySatisfy: [ :each | each first = 1 and: [ (each at: 2) = #follower ] ])
]

{ #category : #tests }
TesseraLeasedRaftNodeTest >> testAPausedLeaderHearsTheAnswersItMissedAgain [
	"The answers to an entry come while the leader has no lease: it takes nothing from them, and commits on those to its next heartbeat."
	| first |
	self elect: 1.
	first := nodes at: 1.
	self propose: #[1] at: 1.
	self lapse: 1.
	self deliverAll.
	self assert: (nodes at: 2) store lastIndex equals: 1.
	self assert: first commitIndex equals: 0.
	(fences at: 1) live: true.
	self timeout: 1 after: 60.
	self deliverAll.
	self assert: first commitIndex equals: 1
]

{ #category : #helpers }
TesseraLeasedRaftNodeTest >> commitPositions [
	^ (stores collect: [ :each | each commitPosition ]) asArray
]

{ #category : #tests }
TesseraLeasedRaftNodeTest >> testEveryVoterKeepsHowFarTheLogIsCommitted [
	"TM9's slice 9a1; §6.4.4, 'Shown committed, by state made from it': with each entry a voter records the commit it knew of before it, and nothing further is written for it; once two rounds of heartbeats bring no entry it records the last commit too, once; and a voter that comes back, which knows less until its leader speaks, lowers nothing. So one voter's store shows what was committed."
	| second |
	self elect: 1.
	1 to: 3 do: [ :i |
		self propose: { i } asByteArray at: 1.
		self deliverAll ].
	self assert: (nodes at: 1) commitIndex equals: 3.
	self assert: (stores at: 1) commitPosition equals: 2.
	self assert: ((stores at: 2) commitPosition between: 1 and: 2).
	self timeout: 1.
	self deliverAll.
	self assert: (nodes at: 2) commitIndex equals: 3.
	self assert: ((stores at: 2) commitPosition between: 1 and: 2).
	2 timesRepeat: [
		self timeout: 1.
		self deliverAll ].
	self assert: self commitPositions equals: { 3. 3. 3 }.
	second := self restart: 2.
	self assert: second store commitPosition equals: 3.
	self propose: #[4] at: 1.
	self deliverAll.
	self assert: (stores at: 2) commitPosition equals: 3
]

{ #category : #tests }
TesseraLeasedRaftNodeTest >> testAVoterWithoutALeaseRecordsNoCommit [
	"§6.4.3: a voter without a live lease writes nothing, the commit position among it."
	self elect: 1.
	self propose: #[1] at: 1.
	self deliverAll.
	self lapse: 2.
	4 timesRepeat: [
		self timeout: 1.
		self deliverAll ].
	self assert: self commitPositions equals: { 1. 0. 1 }
]

{ #category : #tests }
TesseraLeasedRaftNodeTest >> testAHeldVoterBehindItsBaseRecordsNoCommit [
	"A world's hold keeps voter 2 eligible no further than entry 1 while its log is committed and compacted through 3: its record names an entry that its log no longer holds, and it writes no other until the hold ends (found by the review of TM9's slice 9a1: the store refused the write, and the refusal left the voter)."
	| second |
	self elect: 1.
	second := nodes at: 2.
	second holdEligibilityFrom: 2.
	1 to: 3 do: [ :i |
		self propose: { i } asByteArray at: 1.
		self deliverAll ].
	self timeout: 1.
	self deliverAll.
	self assert: second commitIndex equals: 3.
	(stores at: 2) homes: #(2); putCheckpoint: #[9] home: 2 cut: 3 by: 1; compactThrough: 3 by: 1.
	self assert: (stores at: 2) base equals: 3.
	4 timesRepeat: [
		self timeout: 1.
		self deliverAll ].
	self assert: ((stores at: 2) eligibility at: 1) equals: 1.
	second holdEligibilityFrom: nil.
	self assert: second revalidate.
	self assert: self commitPositions equals: { 3. 3. 3 }
]

{ #category : #tests }
TesseraLeasedRaftNodeTest >> testAnEntryAfterASnapshotCountsOnlyOnceValidated [
	"§6.4.3, 'A voter reports only what is eligible': voter 2 led alone and holds four entries, eligible and never committed. The leader of a later term sends its checkpoint through entry 2 in place of them, and then entries 3 and 4, while voter 2 can validate nothing. Its answers name no entry after the checkpoint, so that the leader, which hears nobody else, commits none. (Found by the review of TM9's slice 9a1: the voter took 3 and 4 for eligible, as the entries it had lost were.)"
	| leader second |
	self elect: 2.
	down add: 1; add: 3.
	1 to: 4 do: [ :i |
		self propose: { i } asByteArray at: 2.
		self deliverAll ].
	second := nodes at: 2.
	self assert: second eligibleIndex equals: 4.
	self assert: second commitIndex equals: 0.
	down removeAll: #(1 3).
	down add: 2.
	self elect: 1.
	leader := nodes at: 1.
	1 to: 2 do: [ :i |
		self propose: { i + 10 } asByteArray at: 1.
		self deliverAll ].
	self assert: leader commitIndex equals: 2.
	(stores at: 1) homes: #(2); putCheckpoint: #[9] home: 2 cut: 2 by: 1; compactThrough: 2 by: 1.
	down remove: 2.
	down add: 3.
	second deferValidation: true.
	3 timesRepeat: [
		self timeout: 1.
		self deliverAll ].
	self assert: second store base equals: 2.
	3 to: 4 do: [ :i |
		self propose: { i + 10 } asByteArray at: 1.
		self deliverAll ].
	self timeout: 1.
	self deliverAll.
	self assert: second store lastIndex equals: 4.
	self assert: second eligibleIndex equals: 2.
	self assert: leader commitIndex equals: 2.
	second deferValidation: false.
	self assert: second revalidate.
	self timeout: 1.
	self deliverAll.
	self assert: leader commitIndex equals: 4
]
