"The simulated group of three under the leases of fencing mechanism 3 (§6.4.3; TM4's slice 4f3; T39, T41): the profile's 60-minute leases (Appendix A, L3307) granted by the case's identity authority actor through the world (TesseraWorldLeases), with the authority's traffic taking 1 to 10 ticks each way, 2 ticks to write a transition and 10 to batch one, and the group's Raft timing × 100 — elections after 15 to 30 seconds, heartbeats every 5 — so that an hour of simulated time costs thousands of events rather than hundreds of thousands (4f's Q4; the timing is the port's, which its profile states). Every voter holds a lease before its first durable write (L1649, L2544), one transition grants all three at boot (L2697, L3307), and the leases are renewed at the margin M without a voter ever losing its lease (L3307); the run's oracle finds no validation outside a committed grant's guard (L2694, L2701)."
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
	"§6.4.3 L1649, L2544: mechanism 3 holds from the lineage's first entry: every voter holds a live lease, every validation the oracle saw was under a grant the authority committed and before its guard ended, the lineage lists mechanisms 2 and 3, and a request commits."
	| states |
	states := self ask: #leaseStates.
	self assert: states size equals: 3.
	self assert: (states allSatisfy: [ :each | each at: 2 ]) description: 'every voter holds a live lease'.
	self assert: (self ask: #validationCount) > 0.
	self assert: (self ask: #fenceViolations) isEmpty.
	self assert: (authority request: #lineageMechanisms: with: 1) observation value asArray equals: #(2 3).
	self assert: (self submit: (self attempt: #replenish: with: #(3) token: 'r1' session: alice attempt: 1) at: self leader) isCommitted
]

{ #category : #tests }
TesseraLeaseTest >> testLeasesAreRenewedAtTheMargin [
	"Appendix A L3307: each voter asks again when 30 minutes of its 60 remain, so over 70 minutes three transitions grant the group's leases — at boot, at 30 and at 60 minutes — and no voter is ever without a live lease; the oracle finds nothing, and a request still commits."
	1 to: 7 do: [ :i |
		self runFor: (self minutes: 10).
		self assert: ((self ask: #leaseStates) allSatisfy: [ :each | each at: 2 ]) description: 'every voter is leased after ' , (i * 10) printString , ' minutes' ].
	self assert: (self ask: #leaseTraffic) asArray equals: #(9 3 9).
	self assert: (self ask: #fenceViolations) isEmpty.
	self assert: (self submit: (self attempt: #replenish: with: #(3) token: 'r1' session: alice attempt: 1) at: self leader) isCommitted
]

{ #category : #tests }
TesseraLeaseTest >> testOneTransitionGrantsAllThreeAtBoot [
	"§7.6 L2697, L3307: the three voters' first requests are granted by one transition of three grants, one per voter."
	self assert: (self ask: #leaseTraffic) asArray equals: #(3 1 3)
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
	"§7.3 L2519: the run records when a majority first holds an entry eligible beside the leader's commit index; under mechanism 3 an entry commits only once a majority holds it eligible, so a majority held the committed index eligible no later than the leader committed it."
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
	"§7.6 L2701, its first broken variant: an authority that adds a request to a transition already proposed, where L2697 makes it wait for the next, is caught by the run's oracle (#addedAfterProposal). Voter 2 restarts and asks; while its transition's record is written (5,000 ticks), voter 3 restarts and asks."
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
	"§7.6 L2697: a request that arrives while a transition is outstanding waits for the next one: the same schedule as the broken variant's, with the authority as it is, gives two transitions after the restarts, both voters leased, and the oracle finds nothing."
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
