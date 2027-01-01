"The simulated group of three under the leases of fencing mechanism 3 (§6.4.3; TM4's slice 4f3; T39, T41): the profile's 60-minute leases (Appendix A, L3366) granted by the case's identity authority actor through the world (TesseraWorldLeases), with the authority's traffic taking 1 to 10 ticks each way, 2 ticks to write a transition and 10 to batch one, and the group's Raft timing × 100 — elections after 15 to 30 seconds, heartbeats every 5 — so that an hour of simulated time costs thousands of events rather than hundreds of thousands (4f's Q4; the timing is the port's, which its profile states). Every voter holds a lease before its first durable write (L1659, L2566), one transition grants all three at boot (L2726, L3366), and the leases are renewed at the margin M without a voter ever losing its lease (L3366); the run's oracle finds no validation outside a committed grant's guard (L2723, L2730)."
Class {
	#name : #TesseraLeaseTest,
	#superclass : #TesseraGroupCase,
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #running }
TesseraLeaseTest >> authorityTiming [
	^ #(1 10 2 10)
]

{ #category : #running }
TesseraLeaseTest >> electionTicks [
	^ 60000
]

{ #category : #helpers }
TesseraLeaseTest >> minutes: aCount [
	"aCount simulated minutes in ticks."
	^ aCount * 60000
]

{ #category : #running }
TesseraLeaseTest >> openTicks [
	^ 20000
]

{ #category : #tests }
TesseraLeaseTest >> testEveryVoterIsLeasedBeforeItsFirstWrite [
	"§6.4.3 L1659, L2566: mechanism 3 holds from the lineage's first entry: every voter holds a live lease, every validation the oracle saw was under a grant the authority committed and before its guard ended, the lineage lists mechanisms 2 and 3, and a request commits."
	| states |
	states := self ask: #leaseStates.
	self assert: states size equals: 3.
	self assert: (states allSatisfy: [ :each | each at: 2 ]) description: 'every voter holds a live lease'.
	self assert: (self ask: #validationCount) > 0.
	self assert: (self ask: #fenceViolations) isEmpty.
	self assert: (authority request: #lineageMechanisms: with: 1) observation value asArray equals: #(2 3) asArray.
	self assert: (self submit: (self attempt: #replenish: with: #(3) token: 'r1' session: alice attempt: 1) at: self leader) isCommitted
]

{ #category : #tests }
TesseraLeaseTest >> testLeasesAreRenewedAtTheMargin [
	"Appendix A L3366: each voter asks again when 30 minutes of its 60 remain, so over 70 minutes three transitions grant the group's leases — at boot, at 30 and at 60 minutes — and no voter is ever without a live lease; the oracle finds nothing, and a request still commits."
	1 to: 7 do: [ :i |
		self runFor: (self minutes: 10).
		self assert: ((self ask: #leaseStates) allSatisfy: [ :each | each at: 2 ]) description: 'every voter is leased after ' , (i * 10) printString , ' minutes' ].
	self assert: (self ask: #leaseTraffic) asArray equals: #(9 3 9) asArray.
	self assert: (self ask: #fenceViolations) isEmpty.
	self assert: (self submit: (self attempt: #replenish: with: #(3) token: 'r1' session: alice attempt: 1) at: self leader) isCommitted
]

{ #category : #tests }
TesseraLeaseTest >> testOneTransitionGrantsAllThreeAtBoot [
	"§7.6 L2726, L3366: the three voters' first requests are granted by one transition of three grants, one per voter."
	self assert: (self ask: #leaseTraffic) asArray equals: #(3 1 3) asArray
]

{ #category : #running }
TesseraLeaseTest >> timing [
	"Raft × 100: elections after 15 to 30 seconds, heartbeats every 5."
	^ #(15000 30000 5000 64)
]

{ #category : #running }
TesseraLeaseTest >> usesLeases [
	^ true
]

{ #category : #tests }
TesseraLeaseTest >> testTheRunRecordsTheEligibleMajorityBesideTheCommit [
	"§7.3 L2539: the run records when a majority first holds an entry eligible beside the leader's commit index; under mechanism 3 an entry commits only once a majority holds it eligible, so a majority held the committed index eligible no later than the leader committed it."
	| leader log committed majorities |
	leader := self leader.
	self assert: (self submit: (self attempt: #replenish: with: #(3) token: 'r1' session: alice attempt: 1) at: leader) isCommitted.
	log := self ask: #log.
	committed := (log select: [ :each | each size = 4 and: [ (each at: 2) = leader and: [ (each at: 3) = #committed ] ] ]) last.
	majorities := log select: [ :each | each size = 3 and: [ (each at: 2) = #eligibleMajority ] ].
	self assert: majorities notEmpty.
	self assert: (majorities anySatisfy: [ :each | (each at: 3) >= (committed at: 4) and: [ each first <= committed first ] ]) description: 'a majority held the committed index eligible no later than its commit'
]

{ #category : #tests }
TesseraLeaseTest >> testAnAuthorityThatAddsToAnOutstandingTransitionIsCaught [
	"§7.6 L2730, its first broken variant: an authority that adds a request to a transition already proposed, where L2726 makes it wait for the next, is caught by the run's oracle (#addedAfterProposal). Voter 2 restarts and asks; while its transition's record is written (5,000 ticks), voter 3 restarts and asks."
	| found |
	(authority request: #addToOutstanding: with: true) observation value.
	(world request: #authorityTiming: with: #(1 10 5000 10)) observation value.
	self fault: { #crash. 2 } asReadOnlyCopy.
	self fault: { #restart. 2 } asReadOnlyCopy.
	self runFor: 100.
	self fault: { #crash. 3 } asReadOnlyCopy.
	self fault: { #restart. 3 } asReadOnlyCopy.
	self runFor: 20000.
	found := self ask: #takeFenceViolations.
	self assert: (found anySatisfy: [ :each | (each at: 3) = #addedAfterProposal and: [ (each at: 2) = 3 ] ]) description: 'the grant added to the outstanding transition is caught'
]

{ #category : #tests }
TesseraLeaseTest >> testARequestDuringAnOutstandingTransitionWaitsForTheNext [
	"§7.6 L2726: a request that arrives while a transition is outstanding waits for the next one: the same schedule as the broken variant's, with the authority as it is, gives two transitions after the restarts, both voters leased, and the oracle finds nothing."
	| before |
	before := (self ask: #leaseTraffic) at: 2.
	(world request: #authorityTiming: with: #(1 10 5000 10)) observation value.
	self fault: { #crash. 2 } asReadOnlyCopy.
	self fault: { #restart. 2 } asReadOnlyCopy.
	self runFor: 100.
	self fault: { #crash. 3 } asReadOnlyCopy.
	self fault: { #restart. 3 } asReadOnlyCopy.
	self runFor: 20000.
	self assert: ((self ask: #leaseTraffic) at: 2) - before equals: 2.
	self assert: ((self ask: #leaseStates) allSatisfy: [ :each | each at: 2 ]).
	self assert: (self ask: #fenceViolations) isEmpty
]

{ #category : #helpers }
TesseraLeaseTest >> runUntil: someTicks [
	"Run the world until the simulated time someTicks."
	self runFor: someTicks - self now
]

{ #category : #helpers }
TesseraLeaseTest >> leased [
	"The voters whose holders hold a live lease now."
	^ ((self ask: #leaseStates) select: [ :each | each at: 2 ]) collect: [ :each | each first ]
]

{ #category : #helpers }
TesseraLeaseTest >> leasePreconditionFor: someTicks [
	"§7.2 L2398: before a case isolates the authority, a quorum of the voters holds a lease with more of its duration left, on its holder's timer read with the profile's ε against it, than the case takes and one round of renewal."
	| round |
	round := 1000 * (((self authorityTiming at: 2) * 2) + (self authorityTiming at: 3) + (self authorityTiming at: 4)).
	^ ((self ask: #leaseStates) select: [ :each | (each at: 2) and: [ (each at: 3) / (1 + TesseraProfile leaseEpsilon) > ((someTicks * 1000) + round) ] ]) size >= 2
]

{ #category : #helpers }
TesseraLeaseTest >> commits: aToken at: aNode [
	"Whether a replenishment under aToken, alice's, delivered to aNode commits there."
	| answer |
	answer := self submit: (self attempt: #replenish: with: #(1) token: aToken session: alice attempt: 1) at: aNode.
	^ answer notNil and: [ answer isCommitted ]
]

{ #category : #tests }
TesseraLeaseTest >> testAnOutageShorterThanTheMarginStopsNothing [
	"§7.6 L2722, L2724 (Phase 0: stopping the one authority): stopped for 21 minutes from just before the holders ask again at 30, less than the margin divided by 1 + ε less one round, with every voter up: no home stops. The leases outlast the outage, and the renewals are granted once it returns, before the first leases end at 60."
	self runUntil: (self minutes: 29).
	self assert: (self leasePreconditionFor: (self minutes: 21)).
	self fault: { #authority. #stop } asReadOnlyCopy.
	self runUntil: (self minutes: 39).
	self assert: (self commits: 'r1' at: self leader).
	self runUntil: (self minutes: 50).
	self assert: (self commits: 'r2' at: self leader).
	self fault: { #authority. #start } asReadOnlyCopy.
	self runUntil: (self minutes: 65).
	self assert: self leased size equals: 3.
	self assert: (self commits: 'r3' at: self leader)
]

{ #category : #tests }
TesseraLeaseTest >> testALongerOutageStopsCommitsUntilGrantsResume [
	"§7.6 L2722, L2724: stopped from 29 minutes to 61, past the first leases' end at 60: every voter stops writing once its lease runs out — no leader, no commit — and the group commits again within two minutes of the authority's return (renewal on the holders' backoff, then an election at Raft × 100)."
	self runUntil: (self minutes: 29).
	self fault: { #authority. #stop } asReadOnlyCopy.
	self runUntil: (self minutes: 61).
	self assert: self leased isEmpty.
	self assert: (self ask: #leaders) isEmpty.
	self deny: (self commits: 'r1' at: 1).
	self fault: { #authority. #start } asReadOnlyCopy.
	self runFor: (self minutes: 2).
	self assert: self leased size equals: 3.
	self assert: (self commits: 'r2' at: self leader)
]

{ #category : #tests }
TesseraLeaseTest >> testALeaderIsReplacedWhileTheAuthorityIsAway [
	"§7.2 L2400, one leader replaced: with the lease precondition checked and the authority away, the leader stops; a voter whose lease was checked takes the lead, and the group commits without a grant."
	| first second |
	self assert: (self leasePreconditionFor: (self minutes: 2)).
	self fault: { #authority. #stop } asReadOnlyCopy.
	first := self leader.
	self fault: { #crash. first } asReadOnlyCopy.
	self runFor: (self minutes: 1).
	second := self leader.
	self deny: second = first.
	self assert: (self commits: 'r1' at: second)
]

{ #category : #tests }
TesseraLeaseTest >> testTheWholeGroupRestartedWhileTheAuthorityIsAway [
	"§7.2 L2401, the whole group restarted: with the authority away, every voter restarts; none can show a live lease (no lease survives a restart), so the group makes no durable write — no term, no entry — and elects no leader, however much of the leases was left, until the authority returns and grants anew; it then commits again."
	| before after |
	self fault: { #authority. #stop } asReadOnlyCopy.
	before := (self ask: #roles) collect: [ :each | { each first. each at: 3. each at: 5 } ].
	#(1 2 3) do: [ :each |
		self fault: { #crash. each } asReadOnlyCopy.
		self fault: { #restart. each } asReadOnlyCopy ].
	self runFor: (self minutes: 2).
	self assert: self leased isEmpty.
	self assert: (self ask: #leaders) isEmpty.
	after := (self ask: #roles) collect: [ :each | { each first. each at: 3. each at: 5 } ].
	self assert: after asArray = before asArray description: 'no term and no entry was written'.
	self fault: { #authority. #start } asReadOnlyCopy.
	self runFor: (self minutes: 2).
	self assert: self leased size equals: 3.
	self assert: (self commits: 'r1' at: self leader)
]

{ #category : #tests }
TesseraLeaseTest >> testAnAbsentAuthorityRefusesNewSessionsAndRanges [
	"§7.2 L2402: with the authority unavailable, new sessions and ranges are refused (TesseraAuthorityUnavailable), and a session the home already knows by its statement of issuance keeps working."
	self fault: { #authority. #stop } asReadOnlyCopy.
	self runFor: 10.
	self should: [ TesseraSession issuedBy: authority to: 'carol' utf8Encoded ] raise: TesseraAuthorityUnavailable.
	self should: [ (authority request: #reserveOidsFor:incarnation: with: configuration home with: 1) observation value ] raise: TesseraAuthorityUnavailable.
	self assert: (self commits: 'r1' at: self leader)
]

{ #category : #tests }
TesseraLeaseTest >> testAStopBetweenProposalAndCommitGrantsNothing [
	"§7.6 L2726: the authority stopped after a transition is proposed and before its record is written gives nothing out of it — the voter it was for holds no lease — and once it returns the voter asks again and a later transition grants it."
	| before |
	(world request: #authorityTiming: with: #(1 10 5000 10)) observation value.
	before := (self ask: #leaseTraffic) at: 2.
	self fault: { #crash. 3 } asReadOnlyCopy.
	self fault: { #restart. 3 } asReadOnlyCopy.
	self runFor: 100.
	self fault: { #authority. #stop } asReadOnlyCopy.
	self runFor: 6000.
	self deny: (self leased includes: 3).
	self assert: ((self ask: #leaseTraffic) at: 2) equals: before.
	self fault: { #authority. #start } asReadOnlyCopy.
	self runFor: 20000.
	self assert: (self leased includes: 3).
	self assert: ((self ask: #leaseTraffic) at: 2) equals: before + 1
]

{ #category : #tests }
TesseraLeaseTest >> testAWithheldVoterStopsAtItsExpiry [
	"§7.6 L2729's first half (Phase 0 has one group): the grants of voter 3 withheld, it runs out of lease at 60 minutes and stops writing, while the other two renew and the group commits."
	self fault: { #withholdGrant. 3. true } asReadOnlyCopy.
	self runUntil: (self minutes: 61).
	self assert: (self leased includes: 1).
	self assert: (self leased includes: 2).
	self deny: (self leased includes: 3).
	self assert: (self commits: 'r1' at: self leader)
]

{ #category : #tests }
TesseraLeaseTest >> testSlowHoldersAFastAuthorityAndASuspensionWriteNothingAfterActivation [
	"§7.6 L2723: the holders' timers slow by ε (99/100), the authority's clock fast by ε (101/100), and voter 2's machine suspended from 29 minutes to 62, across its lease's end and the renewals: no acknowledged write after activation — the oracle finds no validation after a grant's guard — since its holder's timer counted through the suspension, and the group goes on and renews."
	#(1 2 3) do: [ :each | self timerRate: 99/100 at: each ].
	self fault: { #authorityRate. 101/100 } asReadOnlyCopy.
	self runUntil: (self minutes: 29).
	self fault: { #suspend. 2. self minutes: 33 } asReadOnlyCopy.
	self runUntil: (self minutes: 45).
	self assert: (self commits: 'r1' at: self leader).
	self runUntil: (self minutes: 66).
	self assert: self leased size equals: 3.
	self assert: (self commits: 'r2' at: self leader)
]

{ #category : #tests }
TesseraLeaseTest >> testALeaseKeptAcrossARestartIsCaught [
	"§7.2 L2401's broken variant (keepLeaseAcrossRestart): a restarted voter that takes over the lease of its last incarnation, measured on a timer started again (L1707 says no lease survives a restart), writes under it, and the run's oracle catches it (#fromEarlierIncarnation)."
	| found |
	self fault: { #keepLeaseAcrossRestart. 3 } asReadOnlyCopy.
	self fault: { #crash. 3 } asReadOnlyCopy.
	self fault: { #restart. 3 } asReadOnlyCopy.
	self runFor: 20000.
	found := self ask: #takeFenceViolations.
	self assert: (found anySatisfy: [ :each | (each at: 2) = 3 and: [ (each at: 3) = #fromEarlierIncarnation ] ]) description: 'the kept lease is caught'.
	self fault: { #crash. 3 } asReadOnlyCopy.
	self runFor: 10.
	self ask: #takeFenceViolations
]

{ #category : #tests }
TesseraLeaseTest >> testMeasuringFromTheLastSendingIsCaught [
	"§7.6 L2730's second broken variant (measureFromLastSending), on L2728's schedule: voters 2 and 3 restart and ask, their grants are committed but withheld for five minutes while they repeat their requests, and the repeats answered with the recorded grants reach them; measured from the last sending, their leases outlive the grants' guards. With the authority stopped before the renewals, one of them asks the other for its support, campaigns, and validates after the guard has ended, and the oracle catches it (#afterGuard). Two voters, since the vote before the vote (TM7's slice 7p): one alone finds nobody to support it, and writes nothing."
	| found |
	#(2 3) do: [ :each |
		self fault: { #measureFromLastSending. each } asReadOnlyCopy.
		self fault: { #withholdGrant. each. true } asReadOnlyCopy.
		self fault: { #crash. each } asReadOnlyCopy.
		self fault: { #restart. each } asReadOnlyCopy ].
	self runFor: (self minutes: 5).
	#(2 3) do: [ :each | self fault: { #withholdGrant. each. false } asReadOnlyCopy ].
	self runFor: 30000.
	self assert: ((self leased includes: 2) and: [ self leased includes: 3 ]).
	self runUntil: (self minutes: 25).
	self fault: { #authority. #stop } asReadOnlyCopy.
	self runUntil: (self minutes: 70).
	found := self ask: #takeFenceViolations.
	self assert: (found anySatisfy: [ :each | (#(2 3) includes: (each at: 2)) and: [ (each at: 3) = #afterGuard ] ]) description: 'a validation after the guard is caught'.
	self assert: self leased isEmpty.
	self ask: #takeFenceViolations
]

{ #category : #tests }
TesseraLeaseTest >> testTheFirstSendingCountsUnderADelayedGrant [
	"§7.6 L2728, the same schedule as the broken variant's with the holder as it is: the lease is measured from the request's first sending, so it ends one lease duration after it on the holder's timer, before the grant's guard, and the oracle finds nothing."
	self fault: { #withholdGrant. 3. true } asReadOnlyCopy.
	self fault: { #crash. 3 } asReadOnlyCopy.
	self fault: { #restart. 3 } asReadOnlyCopy.
	self runFor: (self minutes: 5).
	self fault: { #withholdGrant. 3. false } asReadOnlyCopy.
	self runFor: 30000.
	self assert: (self leased includes: 3).
	self runUntil: (self minutes: 25).
	self fault: { #authority. #stop } asReadOnlyCopy.
	self runUntil: (self minutes: 70).
	self deny: (self leased includes: 3).
	self assert: (self ask: #fenceViolations) isEmpty
]

{ #category : #tests }
TesseraLeaseTest >> testARefusedSignerEndsTheLease [
	"L2410's rule, through TS-0's refusal (T38): once voter 3's holder refuses the authority's key, the lease it holds no longer verifies and ends at once, and no later grant verifies, also after a restart; the other two go on and the group commits."
	self fault: { #refuseSigner. 3 } asReadOnlyCopy.
	self runFor: 10.
	self deny: (self leased includes: 3).
	self assert: (self commits: 'r1' at: self leader).
	self fault: { #crash. 3 } asReadOnlyCopy.
	self fault: { #restart. 3 } asReadOnlyCopy.
	self runFor: (self minutes: 1).
	self deny: (self leased includes: 3).
	self assert: (self leased includes: 1).
	self assert: (self leased includes: 2)
]

{ #category : #tests }
TesseraLeaseTest >> testAStalledValidationIsNotAcknowledged [
	"§6.4.3 L2710–L2712, beyond Phase 0a's gate (4f's Q10): the followers' validation stalled for 20 seconds, a request's entry is written but not acknowledged, so the leader does not commit it and nothing is reported beyond what was eligible; once their validation resumes, the entry commits, and the request's retry is answered with its receipt."
	| leader first retry |
	leader := self leader.
	(#(1 2 3) reject: [ :each | each = leader ]) do: [ :each | self fault: { #stallValidation. each. 20000 } asReadOnlyCopy ].
	first := self submit: (self attempt: #replenish: with: #(1) token: 'r1' session: alice attempt: 1) at: leader.
	self assert: first isNil description: 'not committed while the followers cannot validate'.
	self runFor: 30000.
	retry := self submit: (self attempt: #replenish: with: #(1) token: 'r1' session: alice attempt: 2) at: self leader.
	self assert: retry isCommitted
]

{ #category : #tests }
TesseraLeaseTest >> testLeasesThatEndTogetherCostNoElection [
	"§6.4.3, 'A lease whose signer is refused', and §7.10, 'A rotation under load', for the authority's machine: where the floor refuses the credential that signed every lease, each home commits again within one round of lease requests. The leader pauses without a lease (TesseraRaftNode isPaused), the request that comes meanwhile waits, and it leads on in its term. The authority is away for 6 seconds, so that a heartbeat falls due without a lease: a leader that stepped down then would cost an election of 15 to 30 seconds. The pause ends with the first heartbeat that is due after the grant."
	| leaders answer |
	leaders := self ask: #leaders.
	self assert: leaders size equals: 1.
	self assert: (self commits: 'r1' at: self leader).
	self fault: #(#authority #stop).
	self fault: #(#endLeases).
	self runFor: 6000.
	self assert: self leased isEmpty.
	self fault: #(#authority #start).
	answer := self answerTo: 'r2' at: leaders first last.
	self assert: answer last isCommitted.
	self assert: answer first <= 9000 description: answer first printString , ' ticks until the next commit'.
	self assert: self leased size equals: 3.
	self assert: ((self ask: #leaders) collect: [ :each | each asArray ]) asArray equals: (leaders collect: [ :each | each asArray ]) asArray
]

{ #category : #tests }
TesseraLeaseTest >> testARequestWaitsNoLongerThanThePause [
	"The same with the authority away: no lease comes, the leader steps down once the shortest election timeout has passed, and the request that waited is answered then, uncommitted and with nothing of it in the log. Under the same key it commits once the authority is back."
	| leader answer last |
	leader := self leader.
	self assert: (self commits: 'r1' at: leader).
	self fault: #(#authority #stop).
	self fault: #(#endLeases).
	self runFor: 1.
	last := self commitsNoted.
	answer := self answerTo: 'r2' at: leader.
	self deny: answer last isCommitted.
	self assert: (answer first between: 14000 and: 20500) description: answer first printString , ' ticks until the answer'.
	self assert: (self ask: #leaders) isEmpty.
	self runFor: (self minutes: 1).
	self assert: self commitsNoted equals: last.
	self fault: #(#authority #start).
	self runFor: (self minutes: 2).
	self assert: (self commits: 'r2' at: self leader)
]

{ #category : #helpers }
TesseraLeaseTest >> commitsNoted [
	"How often a voter noted that its commit index advanced."
	^ (self ask: #log) count: [ :each | each size = 4 and: [ (each at: 3) = #committed ] ]
]

{ #category : #helpers }
TesseraLeaseTest >> answerTo: aToken at: aNode [
	"{ the ticks until the answer. the answer } to a replenishment under aToken, alice's, delivered to aNode now; the world runs in steps of 100 ticks, for a minute at most."
	| replies began |
	replies := SharedQueue new: 4.
	began := self now.
	(world request: #invoke:operation:node:at:replyTo: withArguments: { self attempt: #replenish: with: #(1) token: aToken session: alice attempt: 1. #submit:. aNode. began. replies reference } asReadOnlyCopy) observation value.
	[ replies isEmpty and: [ self now - began < (self minutes: 1) ] ] whileTrue: [ self runFor: 100 ].
	self deny: replies isEmpty description: 'an answer to ' , aToken.
	^ { self now - began. replies next }
]

{ #category : #tests }
TesseraLeaseTest >> testWhatWaitedForTheLeaseNamesItsRevision [
	"A strict query waits for its voter's lease, and ticks fall due as it comes back: the query's observation names the revision at which it stands."
	| var revision wrong leader |
	self assert: (self commits: 'r1' at: self leader).
	self probe: true.
	self runFor: 100.
	leader := self leader.
	1 to: 6 do: [ :round |
		self fault: #(#authority #stop).
		self fault: #(#endLeases).
		self runFor: 1.
		self deliver: (TesseraTce encode: (TesseraRecords queryReceiver: (TesseraQualifiedReference timeline: 1 oid: root oid) operation: (TesseraRecords sendOperation: #count) arguments: #() declared: #())) operation: #query: at: leader after: 1.
		self runFor: 500 * round.
		self fault: #(#authority #start).
		self runFor: 20000 ].
	revision := 0.
	wrong := OrderedCollection new.
	(self ask: #committedLog) do: [ :each | | entry |
		entry := TesseraTce decode: each payload.
		entry first = 72 ifFalse: [ revision := revision + 1 ].
		(entry first = 66 and: [ ((TesseraTce decode: (entry at: 2)) at: 4) ~= revision ]) ifTrue: [ wrong add: { each index. revision. (TesseraTce decode: (entry at: 2)) at: 4 } ] ].
	self assert: wrong isEmpty
]
