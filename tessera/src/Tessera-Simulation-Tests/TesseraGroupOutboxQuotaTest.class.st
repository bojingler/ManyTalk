"The outbox quota across the homes of a group (TESSERA §2.4 L1031 to L1033, 'When a home or group reaches its outbox quota'; L1107; Appendix A, Outbox quota; TM6's slice 6i; the ground is TesseraDispatchCase's): two homes in one simulated group, each under a home quota of 1,000 bytes and both under a group quota of 1,500 — Appendix A's 32 MiB and 256 MiB scaled, a ratio of 2/3 where the profile's is 1/8, so that the group fills before either home does —, which the run reports. The group's leader keeps the account across the homes (TesseraOutboxAccount) and reserves each effectful transition's charge before proposing it. The cases: while the journal is unavailable, one home's sales fill the group's quota below its own, and the next effectful mutation at either home is NotAdmitted(OutboxBacklogExceeded) and recorded nowhere, while a mutation without effects, a strict read and a lookup at either go on (L1033); one home's stalled outbox holds back its neighbour's effects until the journal recovers and its items are compacted, after which the neighbour's are admitted again (L1107); and the account a new leader keeps is the same, from its replicas' reports, also where a voter, or all of them, started again and their replicas began with a checkpoint."
Class {
	#name : #TesseraGroupOutboxQuotaTest,
	#superclass : #TesseraDispatchCase,
	#instVars : [ 'second', 'secondRoot', 'secondTarget' ],
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #running }
TesseraGroupOutboxQuotaTest >> configure: aConfiguration [
	"Both homes dispatch their outboxes (§6.4.5), each under a home quota of 1,000 bytes and both under a group quota of 1,500 (§2.4 L1031; Appendix A's 32 MiB and 256 MiB scaled, as a run may and must report with their ratio, L1107)."
	^ (aConfiguration withDispatchMode: #nonProduction) withOutboxQuota: 1000 group: 1500
]

{ #category : #running }
TesseraGroupOutboxQuotaTest >> setUp [
	super setUp.
	second := self newHomeConfiguration.
	secondRoot := self openHome: second.
	secondTarget := RemoteStandIn for: (Smalltalk at: self rootClass) oid: secondRoot oid timeline: 1
]

{ #category : #helpers }
TesseraGroupOutboxQuotaTest >> atSecond: aSelector with: someArguments token: aToken [
	"Alice's first attempt of aSelector at the second home's root, delivered to the leader's replica of it; the response the caller received, or nil."
	| replies |
	replies := SharedQueue new: 4.
	(world request: #invoke:operation:node:home:at:replyTo: withArguments: { Tessera attemptOn: secondTarget requestId: (alice requestId: aToken) send: aSelector withArguments: someArguments attempt: 1. #submit:. self leader. second home. self now. replies reference } asReadOnlyCopy) observation value.
	self runFor: 3000.
	replies size = 0 ifTrue: [ ^ nil ].
	^ replies next
]

{ #category : #helpers }
TesseraGroupOutboxQuotaTest >> lookUpAtSecond: aToken [
	"A status lookup of alice's sale aToken at the second home, through the leader."
	| replies |
	replies := SharedQueue new: 4.
	(world request: #invoke:operation:node:home:at:replyTo: withArguments: { Tessera attemptOn: secondTarget requestId: (alice requestId: aToken) send: #sellOneFor: withArguments: { aToken } attempt: 1. #lookUp:. self leader. second home. self now. replies reference } asReadOnlyCopy) observation value.
	self runFor: 3000.
	^ replies next
]

{ #category : #helpers }
TesseraGroupOutboxQuotaTest >> backlogOf: aHome at: aNode [
	"The outbox backlog of aNode's replica of aHome, in bytes."
	^ ((world request: #homeOf:home: withArguments: { aNode. aHome } asReadOnlyCopy) observation value request: #outboxBacklog) observation value
]

{ #category : #helpers }
TesseraGroupOutboxQuotaTest >> accountAt: aNode [
	"aNode's outbox account, { total. { home. backlog. reserved } of each home } (TesseraOutboxAccount report)."
	^ (world request: #outboxAccountOf: withArguments: { aNode } asReadOnlyCopy) observation value
]

{ #category : #helpers }
TesseraGroupOutboxQuotaTest >> homes [
	"{ the case's home. the second home }, their IDs."
	^ { configuration home. second home }
]

{ #category : #helpers }
TesseraGroupOutboxQuotaTest >> fillGroup [
	"With the journal unavailable and both stocks replenished, four sales at the case's home and then sales at the second home until one is refused: answers { the second home's sales committed. the refused token. its response }."
	| var count var refused |
	self fault: #(#journal #unavailable).
	self assert: (self replenish: 20 token: 'r0') isCommitted.
	self assert: (self atSecond: #replenish: with: #(20) token: 'q0') isCommitted.
	1 to: 4 do: [ :i | self assert: (self sell: 's' , i printString) isCommitted ].
	count := 0.
	refused := nil.
	[ refused isNil and: [ count < 10 ] ] whileTrue: [ | token response |
		count := count + 1.
		token := 't' , count printString.
		response := self atSecond: #sellOneFor: with: { token } token: token.
		response isCommitted ifFalse: [ refused := { token. response } ] ].
	self assert: refused notNil description: 'the group quota was reached'.
	^ { count - 1. refused first. refused last }
]

{ #category : #tests }
TesseraGroupOutboxQuotaTest >> testTheGroupsQuotaHoldsBackEitherHomesEffects [
	"§2.4 L1031 to L1033: with the journal unavailable, sales at the two homes fill the group's quota while each home stays below its own. The next effect-producing mutation at either home is NotAdmitted(OutboxBacklogExceeded), proposes nothing and is recorded nowhere (item 1); a mutation without effects, a strict read and a lookup at either home still commit (item 2). The leader's account is the two homes' applied backlogs, within the group's quota."
	| filled first secondBacklog account |
	filled := self fillGroup.
	self assert: filled first >= 2.
	self assert: filled last kind equals: #notAdmitted.
	self assert: filled last text equals: #OutboxBacklogExceeded.
	first := self backlogOf: self homes first at: self leader.
	secondBacklog := self backlogOf: self homes last at: self leader.
	self assert: secondBacklog + 168 <= 1000 description: 'the second home alone would admit the sale: the group refused it'.
	self assert: first + secondBacklog + 168 > 1500.
	self assert: (self lookUpAtSecond: (filled at: 2)) kind equals: #unrecorded.
	self assert: (self sell: 's5') text equals: #OutboxBacklogExceeded.
	self assert: first + 168 <= 1000 description: 'the case''s home alone would admit it too'.
	self assert: (self lookUpSale: 's5') kind equals: #unrecorded.
	self assert: (self replenish: 1 token: 'r1') isCommitted.
	self assert: (self atSecond: #replenish: with: #(1) token: 'q1') isCommitted.
	self assert: (self queryAt: self leader selector: #count with: #()) result equals: 17.
	account := self accountAt: self leader.
	self assert: account first equals: first + secondBacklog.
	self assert: account first <= 1500.
	self assert: (account last collect: [ :each | each last ]) asArray = #(0 0) asArray description: 'no reservation outlives its transition'.
	(1 to: 3) do: [ :node | self assert: (self accountAt: node) first equals: account first ]
]

{ #category : #tests }
TesseraGroupOutboxQuotaTest >> testAStalledOutboxHoldsBackItsNeighbourUntilItDrains [
	"§2.4 L1107: one home's stalled outbox can exhaust the group's quota. While the journal is unavailable the second home's effects are refused for the group's sake; once the journal recovers and both homes' items are registered, dispatched, resolved and compacted, the account drops to nothing and the second home's sales are admitted again."
	| filled |
	filled := self fillGroup.
	self assert: filled last text equals: #OutboxBacklogExceeded.
	self fault: #(#journal #available).
	self runFor: 12000.
	(1 to: 3) do: [ :node | self assert: (self accountAt: node) first = 0 description: 'every item compacted, at every voter''s account' ].
	self assert: (self atSecond: #sellOneFor: with: #('u1') token: 'u1') isCommitted.
	self assert: (self sell: 's9') isCommitted
]

{ #category : #tests }
TesseraGroupOutboxQuotaTest >> testANewLeaderKeepsTheGroupsAccount [
	"The account is leader memory that every voter keeps from its replicas' reports as they apply, followers too: once the leader crashes, the voter elected next holds the same account, with no reservation of the earlier term, and refuses the second home's next effect for the group's sake as the old leader did."
	| filled before oldLeader |
	filled := self fillGroup.
	before := (self accountAt: self leader) first.
	oldLeader := self leader.
	self fault: { #crash. oldLeader } asReadOnlyCopy.
	self runFor: 5000.
	self deny: self leader = oldLeader.
	self assert: (self accountAt: self leader) first equals: before.
	self assert: (self atSecond: #sellOneFor: with: #('t9') token: 't9') text equals: #OutboxBacklogExceeded.
	self assert: (self atSecond: #replenish: with: #(1) token: 'q2') isCommitted
]

{ #category : #tests }
TesseraGroupOutboxQuotaTest >> testTwoHomesAtTheEdgeOfTheGroupsQuotaAreAdmittedOneAtATime [
	"§2.4 L1031, the group's quota at its edge: with room in the group for one more sale, a sale delivered to each home in the same instant evaluates in each home's own turn, and both reach the leader's account; exactly one is reserved and committed, the other refused NotAdmitted(OutboxBacklogExceeded) and recorded nowhere, and the group's backlog stays within its quota. Applied backlogs alone, without the reservation, would have admitted both."
	| var repliesA var repliesB before responses committed account |
	self fault: #(#journal #unavailable).
	self assert: (self replenish: 20 token: 'r0') isCommitted.
	self assert: (self atSecond: #replenish: with: #(20) token: 'q0') isCommitted.
	1 to: 4 do: [ :i | self assert: (self sell: 's' , i printString) isCommitted ].
	1 to: 3 do: [ :i | self assert: (self atSecond: #sellOneFor: with: { 't' , i printString } token: 't' , i printString) isCommitted ].
	before := (self accountAt: self leader) first.
	self assert: before + 168 + 168 > 1500 description: 'room for one sale, not two'.
	repliesA := SharedQueue new: 4.
	repliesB := SharedQueue new: 4.
	(world request: #invoke:operation:node:home:at:replyTo: withArguments: { Tessera attemptOn: target requestId: (alice requestId: 'x') send: #sellOneFor: withArguments: #('x') attempt: 1. #submit:. self leader. self homes first. self now. repliesA reference } asReadOnlyCopy) observation value.
	(world request: #invoke:operation:node:home:at:replyTo: withArguments: { Tessera attemptOn: secondTarget requestId: (alice requestId: 'y') send: #sellOneFor: withArguments: #('y') attempt: 1. #submit:. self leader. self homes last. self now. repliesB reference } asReadOnlyCopy) observation value.
	self runFor: 3000.
	responses := { repliesA next. repliesB next }.
	committed := responses select: [ :each | each isCommitted ].
	self assert: committed size equals: 1.
	self assert: (responses detect: [ :each | each isCommitted not ]) text equals: #OutboxBacklogExceeded.
	account := self accountAt: self leader.
	self assert: account first > before description: 'one sale''s items were added'.
	self assert: account first <= 1500
]

{ #category : #tests }
TesseraGroupOutboxQuotaTest >> testTheQuotasAndTheirRatioAreReported [
	"§2.4 L1107: the per-home and group quotas and their ratio are reported — Appendix A's 32 MiB and 256 MiB, 1/8, and this run's scaled 1,000 and 1,500 bytes, 2/3, which every home of the group is given alike."
	self assert: TesseraProfile outboxQuota equals: 33554432.
	self assert: TesseraProfile groupOutboxQuota equals: 268435456.
	self assert: TesseraProfile outboxQuotaRatio equals: 1 / 8.
	self assert: configuration outboxQuota / configuration groupOutboxQuota equals: 2 / 3.
	self assert: second groupOutboxQuota equals: configuration groupOutboxQuota
]

{ #category : #helpers }
TesseraGroupOutboxQuotaTest >> checkpointBoth [
	"The leader's replicas of both homes commit a checkpoint each, and every voter's store keeps its copy."
	self homes do: [ :each |
		(world request: #checkpoint:home:at: withArguments: { self leader. each. self now } asReadOnlyCopy) observation value.
		self runFor: 3000 ]
]

{ #category : #tests }
TesseraGroupOutboxQuotaTest >> testARestartedVoterKeepsTheGroupsAccount [
	"A replica that starts again from its voter's copy holds the outbox items that the copy has, and its voter's account has to know them: a follower restarted while nothing else happens keeps the account that the voters have which went on running."
	| before follower backlogs |
	self fillGroup.
	self checkpointBoth.
	before := (self accountAt: self leader) first.
	follower := #(1 2 3) detect: [ :each | each ~= self leader ].
	self fault: { #crash. follower } asReadOnlyCopy.
	self runFor: 500.
	self fault: { #restart. follower } asReadOnlyCopy.
	self runFor: 3000.
	backlogs := self homes inject: 0 into: [ :sum :each | sum + (self backlogOf: each at: follower) ].
	self assert: backlogs = before description: 'the restarted replicas hold ' , backlogs printString , ' of ' , before printString , ' bytes'.
	self assert: (self accountAt: follower) first = before description: 'the account of the restarted voter: ' , (self accountAt: follower) printString , ', of the leader: ' , (self accountAt: self leader) printString
]

{ #category : #tests }
TesseraGroupOutboxQuotaTest >> testAGroupThatWasRestartedKeepsItsQuota [
	"The three machines stop and start again while the journal is unavailable. The leader that is elected then refuses the next effect for the group's sake, as the one before did."
	| filled before response |
	filled := self fillGroup.
	self checkpointBoth.
	before := (self accountAt: self leader) first.
	#(1 2 3) do: [ :each | self fault: { #crash. each } asReadOnlyCopy ].
	self runFor: 500.
	#(1 2 3) do: [ :each | self fault: { #restart. each } asReadOnlyCopy ].
	self runFor: 5000.
	response := self atSecond: #sellOneFor: with: #('t9') token: 't9'.
	self assert: response text = #OutboxBacklogExceeded description: 'the quota is 1500 bytes, and the outboxes held ' , before printString , '; the next sale: ' , response kind , ', and then they hold ' , (self homes inject: 0 into: [ :sum :each | sum + (self backlogOf: each at: self leader) ]) printString
]
