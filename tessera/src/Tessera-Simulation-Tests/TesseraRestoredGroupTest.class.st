"A simulated group restored from a backup into a new lineage while the old one still runs (TESSERA §6.4.3, §6.4.4; §7.6; TM9's slice 9d)."
Class {
	#name : #TesseraRestoredGroupTest,
	#superclass : #TesseraRestorationCase,
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #tests }
TesseraRestoredGroupTest >> testAGroupIsRestoredAndOldRequestsAreKnownOrUnknown [
	"§7.6 L2679 to L2682. r1 stands in the backup; r2, and carol's session with its r1, came after it. The new group waits until the old lineage's leases have run out, installs its fence, and admits nothing until its baseline is declared."
	| carol dave |
	self assert: (self replenish: 5 token: 'r1' as: alice) isCommitted.
	self backUp.
	self assert: (self replenish: 5 token: 'r2' as: alice) isCommitted.
	carol := self sessionOf: 'carol'.
	self assert: (self replenish: 5 token: 'r1' as: carol) isCommitted.
	self restore.
	dave := self sessionOf: 'dave'.
	self runFor: (self minutes: 4).
	self assert: (self ask: #leaders) isEmpty.
	self assert: ((self refusalOf: [ self declareBaseline ]) includesSubstring: 'may still be in force').
	self runFor: (self minutes: 8).
	self assert: self controlKinds equals: #(106) asArray.
	{ alice. carol } do: [ :each | self assert: (self replenish: 5 token: 'r1' as: each) kind equals: #outcomeUnknown ].
	self assert: (self replenish: 5 token: 'r1' as: dave) text equals: #Unreconciled.
	self assert: (self queryAt: self leader selector: #count with: #()) text equals: #Unreconciled.
	self declareBaseline.
	self runFor: 20000.
	self assert: self controlKinds equals: #(106 108) asArray.
	self assert: (self replenish: 5 token: 'r1' as: alice) isCommitted.
	self assert: (self replenish: 5 token: 'r2' as: alice) kind equals: #outcomeUnknown.
	self assert: (self lookUp: 'r2' as: alice) kind equals: #outcomeUnknown.
	self assert: (self replenish: 5 token: 'r1' as: carol) kind equals: #outcomeUnknown.
	self assert: (self queryAt: self leader selector: #count with: #()) result equals: 5.
	self assert: (self replenish: 7 token: 'r1' as: dave) isCommitted.
	self assert: (self queryAt: self leader selector: #count with: #()) result equals: 12.
	self runFor: 20000.
	self assertReplicasAgree
]

{ #category : #tests }
TesseraRestoredGroupTest >> testAnOldQuorumThatRunsOnIsOverBeforeTheNewGroupBegins [
	"§7.6 L2683. The old group still has its leases when it is fenced, and commits under them. The new one commits nothing until the last of them has run out; the old one commits nothing from then on."
	| last var answer |
	self assert: (self replenish: 5 token: 'r1' as: alice) isCommitted.
	self backUp.
	self restore.
	self runFor: (self minutes: 2).
	self inOld: [ self assert: (self replenish: 5 token: 'r2' as: alice) isCommitted ].
	self activate.
	last := (self inOld: [ self commitTimes ]) last.
	self assert: self commitTimes first > last description: { self commitTimes first. last } printString.
	self inOld: [
		self assert: (self ask: #leaders) isEmpty.
		answer := #(1 2 3) collect: [ :each | self submit: (self attempt: #replenish: with: #(5) token: 'r3' session: alice attempt: 1) at: each ].
		self assert: (answer allSatisfy: [ :each | each isNil or: [ each kind = #redirect ] ]) description: answer printString.
		self assert: self commitTimes last equals: last ].
	self assert: (self verdictOn: 'r2' as: alice) equals: #completed.
	self assert: (self replenish: 5 token: 'r2' as: alice) kind equals: #outcomeUnknown
]

{ #category : #helpers }
TesseraRestoredGroupTest >> startAgain: aNode [
	self fault: { #crash. aNode } asReadOnlyCopy.
	self fault: { #restart. aNode } asReadOnlyCopy
]

{ #category : #tests }
TesseraRestoredGroupTest >> testAnOldVoterThatStartsAgainAfterTheFenceGetsNoLease [
	"§7.6 L2684: neither while the leases of the others last nor afterwards."
	| last |
	self assert: (self replenish: 5 token: 'r1' as: alice) isCommitted.
	self backUp.
	self restore.
	self inOld: [
		self startAgain: 1.
		self runFor: (self minutes: 1).
		self assert: ((self ask: #leaseStates) collect: [ :each | each at: 2 ]) asArray equals: #(false true true) asArray.
		#(2 3) do: [ :each | self startAgain: each ] ].
	last := (self inOld: [ self commitTimes ]) last.
	self activate.
	self inOld: [
		self deny: ((self ask: #leaseStates) anySatisfy: [ :each | each at: 2 ]).
		self assert: ((self ask: #authorityLog) anySatisfy: [ :each | (each at: 2) = #refused and: [ each last includesSubstring: 'no group 1 in lineage 2' ] ]).
		self assert: (self ask: #leaders) isEmpty.
		self assert: self commitTimes last equals: last ].
	self assert: (self replenish: 5 token: 'r1' as: alice) isCommitted
]

{ #category : #tests }
TesseraRestoredGroupTest >> testAWriteThatStallsAcrossTheFenceIsNeverReported [
	"§7.6 L2710 and L2711. Both followers have written the entry and not validated it when their leases end. The stall ends, they start again, the leader's heartbeats match their logs: the entry is not committed. The bytes stand on three disks, so that nobody may say that the key was not admitted either."
	| var answer |
	self assert: (self replenish: 5 token: 'r1' as: alice) isCommitted.
	self backUp.
	self restore.
	self inOld: [
		self holdNextRequest: #validation for: (self minutes: 11).
		answer := self replenish: 5 token: 'r2' as: alice ].
	self assert: answer isNil.
	self runFor: (self minutes: 11).
	self inOld: [ #(1 2 3) do: [ :each |
		self fault: { #crash. each } asReadOnlyCopy.
		self fault: { #restart. each } asReadOnlyCopy ] ].
	self activate.
	self inOld: [ self assert: (self ask: #leaders) isEmpty ].
	self assert: (self verdictOn: 'r2' as: alice) equals: #open.
	self assert: (self verdictOn: 'r1' as: alice) equals: #completed.
	self assert: (self replenish: 5 token: 'r2' as: alice) kind equals: #outcomeUnknown
]

{ #category : #tests }
TesseraRestoredGroupTest >> testAQuorumThatIsLearnedLateIsFound [
	"§7.6 L2713: both followers validated the entry in time, and their acknowledgments arrive after the fence holds. No new quorum was formed; what the voters kept shows the key completed."
	| var answer |
	self assert: (self replenish: 5 token: 'r1' as: alice) isCommitted.
	self backUp.
	self restore.
	self inOld: [
		self holdNextRequest: #acks for: (self minutes: 11).
		answer := self replenish: 5 token: 'r2' as: alice ].
	self assert: answer isNil.
	self activate.
	self assert: (self verdictOn: 'r2' as: alice) equals: #completed.
	self assert: (self replenish: 5 token: 'r2' as: alice) kind equals: #outcomeUnknown
]

{ #category : #tests }
TesseraRestoredGroupTest >> testAHomeCreatedInTheNewLineageIsCompleteForOldSessions [
	"§7.6 L2705; §6.4.3: it did not exist in the old lineage, so nothing can have been admitted at it: ClosedSession, not OutcomeUnknown."
	| further reference dave key |
	self assert: (self replenish: 5 token: 'r1' as: alice) isCommitted.
	self backUp.
	self restore.
	self activate.
	dave := self sessionOf: 'dave'.
	further := self newHomeConfigurationInGroup: self groupName.
	reference := self openHome: further.
	self runFor: 20000.
	target := RemoteStandIn for: (Smalltalk at: self rootClass) oid: reference oid timeline: 1.
	key := [ :session | | replies |
		replies := SharedQueue new: 4.
		(world request: #invoke:operation:node:home:at:replyTo: withArguments: { self attempt: #replenish: with: #(5) token: 'n1' session: session attempt: 1. #submit:. self leader. further home. self now. replies reference } asReadOnlyCopy) observation value.
		self runFor: 5000.
		replies next ].
	self assert: (key value: alice) kind equals: #closedSession.
	self assert: (key value: dave) isCommitted.
	self assert: self controlKinds equals: #(106 108 106 108) asArray
]

{ #category : #tests }
TesseraRestoredGroupTest >> testAGroupWhoseMachinesAllStartAgainServesAsBefore [
	"In service, and then without power: the new leader does not know that its fence is committed, or anything after it, until an entry of its own is."
	| dave kinds |
	self assert: (self replenish: 5 token: 'r1' as: alice) isCommitted.
	self backUp.
	self restore.
	self activate.
	dave := self sessionOf: 'dave'.
	self assert: (self replenish: 7 token: 'r1' as: dave) isCommitted.
	#(1 2 3) do: [ :each |
		self fault: { #crash. each } asReadOnlyCopy.
		self fault: { #restart. each } asReadOnlyCopy ].
	self runFor: (self minutes: 2).
	self assert: (self replenish: 7 token: 'r1' as: dave) isCommitted.
	self assert: (self replenish: 5 token: 'new' as: alice) kind equals: #outcomeUnknown.
	self assert: (self queryAt: self leader selector: #count with: #()) result equals: 12.
	kinds := self controlKinds.
	self assert: { kinds first. kinds at: 2 } equals: { 106. 108 }.
	self assertReplicasAgree
]

{ #category : #tests }
TesseraRestoredGroupTest >> testTheLeadersOwnStalledWriteCountsForNothing [
	"§7.6 L2712: the leader and one follower have written the entry and not validated it, the other follower has. The leader must not count itself: two of three hold it, by its own bytes, and it is not committed."
	| var answer |
	self assert: (self replenish: 5 token: 'r1' as: alice) isCommitted.
	self backUp.
	self restore.
	self inOld: [ | leader |
		leader := self leader.
		{ leader. leader \\ 3 + 1 } do: [ :each | self fault: { #stallValidation. each. self minutes: 11 } asReadOnlyCopy ].
		self runFor: 1.
		answer := self replenish: 5 token: 'r2' as: alice ].
	self assert: answer isNil.
	self activate.
	self inOld: [ self assert: (self ask: #leaders) isEmpty ].
	self assert: (self verdictOn: 'r2' as: alice) equals: #open.
	self assert: (self replenish: 5 token: 'r2' as: alice) kind equals: #outcomeUnknown
]

{ #category : #helpers }
TesseraRestoredGroupTest >> atEvery: someFaults [
	"Each of someFaults, by name, at every voter of the case's world."
	someFaults do: [ :name | #(1 2 3) do: [ :each | self fault: { name. each } asReadOnlyCopy ] ]
]

{ #category : #helpers }
TesseraRestoredGroupTest >> atEveryOld: someFaults [
	"The same at the voters of the lineage before."
	self inOld: [ self atEvery: someFaults ]
]

{ #category : #tests }
TesseraRestoredGroupTest >> testACommittedEntryWhoseRecordsWereLostStaysOpen [
	"§7.6 L2714. Every voter validated r2 and acknowledged it, its caller has the answer, and all of them stop before a record of eligibility or a commit position that covers it is durable. They come back after their leases have run out and commit nothing. Three disks hold the entry, and nothing on them says whether it counted: it is neither recovered nor called never admitted."
	self assert: (self replenish: 5 token: 'r1' as: alice) isCommitted.
	self backUp.
	self atEvery: #(#delayRecord).
	self assert: (self replenish: 5 token: 'r2' as: alice) isCommitted.
	self restore.
	self atEveryOld: #(#crash).
	self runFor: (self minutes: 11).
	self atEveryOld: #(#restart).
	self activate.
	self inOld: [ self assert: (self ask: #leaders) isEmpty ].
	self assert: (self verdictOn: 'r2' as: alice) equals: #open.
	self assert: (self verdictOn: 'r1' as: alice) equals: #completed.
	self assert: (self lookUp: 'r2' as: alice) kind equals: #outcomeUnknown
]

{ #category : #tests }
TesseraRestoredGroupTest >> testARecordThatReachesTheDiskAfterTheFenceCounts [
	"§7.6 L2715: the same, but the records arrive after the fence holds, and the voters stop only then. What they say was settled before it, so the entry is shown committed."
	self assert: (self replenish: 5 token: 'r1' as: alice) isCommitted.
	self backUp.
	self atEvery: #(#delayRecord).
	self assert: (self replenish: 5 token: 'r2' as: alice) isCommitted.
	self restore.
	self runFor: (self minutes: 11).
	self atEveryOld: #(#writeRecord #crash #restart).
	self activate.
	self assert: (self verdictOn: 'r2' as: alice) equals: #completed
]

{ #category : #helpers }
TesseraRestoredGroupTest >> verdictOnAnEntryNobodyValidatedAfter: someFaults [
	"r2 is written by all and validated by no follower when the voters stop, after someFaults at each of them; they come back after their leases have run out."
	self assert: (self replenish: 5 token: 'r1' as: alice) isCommitted.
	self backUp.
	self restore.
	self inOld: [
		self holdNextRequest: #validation for: (self minutes: 11).
		self assert: (self replenish: 5 token: 'r2' as: alice) isNil ].
	self atEveryOld: someFaults.
	self atEveryOld: #(#crash).
	self runFor: (self minutes: 11).
	self atEveryOld: #(#restart).
	self activate.
	self inOld: [ self assert: (self ask: #leaders) isEmpty ].
	^ self verdictOn: 'r2' as: alice
]

{ #category : #tests }
TesseraRestoredGroupTest >> testAnHonestRecordLeavesAnEntryNobodyValidatedOpen [
	"The control of the case that follows."
	self assert: (self verdictOnAnEntryNobodyValidatedAfter: #()) equals: #open
]

{ #category : #tests }
TesseraRestoredGroupTest >> testARecordWrittenBeforeTheValidationIsTheCounterexample [
	"§7.6 L2716: a voter that writes its record with the write has an entry taken for committed that never was."
	self assert: (self verdictOnAnEntryNobodyValidatedAfter: #(#recordUnvalidated)) equals: #completed
]

{ #category : #tests }
TesseraRestoredGroupTest >> testAFencedVoterThatRunsOnHidesNothing [
	"§7.6 L2738. A voter of the port writes nothing without a lease; here voter 1 does so all the same after the fence, and its disk gets a later term and a vote that nobody validated. Its record of eligibility keeps naming the term and the vote of before, and what the voters show stays shown."
	| record disk before |
	self assert: (self replenish: 5 token: 'r1' as: alice) isCommitted.
	self backUp.
	self assert: (self replenish: 5 token: 'r2' as: alice) isCommitted.
	self runFor: 20000.
	self restore.
	self runFor: (self minutes: 11).
	record := [ self inOld: [ (self ask: #retainedVoters) first instVarNamed: 'eligibility' ] ].
	disk := [ self inOld: [ (world request: #termAndVoteOf: with: 1) observation value ] ].
	before := { record value. disk value }.
	self inOld: [ self fault: { #writeLaterVote. 1 } asReadOnlyCopy ].
	self activate.
	self assert: disk value asArray equals: { before last first + 7. 3 }.
	self assert: record value asArray equals: before first asArray.
	self assert: { before first at: 3. before first at: 4 } equals: before last asArray.
	self assert: (self verdictOn: 'r2' as: alice) equals: #completed.
	self assert: (self verdictOn: 'never' as: alice) equals: #notAdmitted
]
