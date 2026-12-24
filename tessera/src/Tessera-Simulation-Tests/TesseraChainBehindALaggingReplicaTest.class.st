"A chain behind a lagging replica (TESSERA §7.2 L2301; §1.2 rule 5, 'After an answer shows an OID published', 'Not a fetch, and not bounded by the deadline'; TM5's slice 5e6), on the ground of TesseraLaggingReplicaCase: once B's replica on A's leader's machine is cut off, B and C publish a deeply immutable chain that alternates between them, M_1 → C_1 → M_2 → … → M_8 (TesseraShopFixture publishLink:holding:, labelled 1 to 15 along it), which that replica lags, and B's entries are made slower than A's staging deadline of one second (#slowAcks, slowAckTicks; secondDeadlineMicros). A key at A declares M_1 alone and sums the labels along the chain (sumAlong:). It awaits B once in all: at its deadline it gives up its place to await publication, keeping no more than one revision for B — none before the answer comes — and nothing for each member but the OID it awaits, and once the answer shows M_1 published every fetch of a member of B on the chain names the answer's revision, the lagging replica declines it and another supplier answers it, each member fetched once from each; the key commits. L2301's repeat, with an OID of B whose range is in neither A's cache nor its state (the authority awaited once and B once, and no more), is not run yet: the port routes an OID by the home its bits name, and routing by the records of range reservations comes with slice 5m. The case with the object collected after the answer is §7.5's (L2593), which the port does not run: Appendix A disables deletion. The fetches' least revisions are read from the world's fetch log, what a parked staging keeps from A's leader (TesseraHome parkedMemory), sampled every 50 ticks while A's leader is free to answer (parkedMemoryAtA)."
Class {
	#name : #TesseraChainBehindALaggingReplicaTest,
	#superclass : #TesseraLaggingReplicaCase,
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #running }
TesseraChainBehindALaggingReplicaTest >> secondDeadlineMicros [
	"A's staging deadline: one second, so that B's entries, slowAckTicks late, are slower than it (§7.2 L2301)."
	^ 1000000
]

{ #category : #running }
TesseraChainBehindALaggingReplicaTest >> slowAckTicks [
	"How late B's followers acknowledge its entries once the chain is published: 2,500 ticks, two and a half of A's deadlines (#slowAcks)."
	^ 2500
]

{ #category : #tests }
TesseraChainBehindALaggingReplicaTest >> testAChainBehindALaggingReplicaAwaitsTheFirstHomeOnce [
	"§7.2 L2301, 'A chain behind a lagging replica'; §1.2 rule 5, 'After an answer shows an OID published' (TM5's slice 5e6): the key at A declares M_1, the first of the chain M_1 → C_1 → … → M_8 that B's lagging replica lags, with B's entries slower than A's deadline. The key's first fetch of M_1 goes to the lagging replica, names no revision and finds nothing published; the key awaits B, gives up its place at its deadline to await publication, keeping one revision for B at most and one OID awaited, and comes back when the answer shows M_1 published. Every fetch of B after it names the answer's revision: M_1's is declined by the lagging replica and answered by another, and so is each further member's, each member fetched once from each, so that B is awaited once in all, one request; the key commits the sum of the labels, 120. What A keeps is sampled every 50 ticks while A's leader is free to answer (parkedMemoryAtA)."
	| var link leader mark key replies var waited memory var sample response holds revision log ofB members order |
	self cutOffTheStagersSupplier.
	link := self publishAtB: #publishLink:holding: with: { 15. nil } reading: #() token: 'm8'.
	7 to: 1 by: -1 do: [ :k |
		link := self publishAtC: #publishLink:holding: with: { 2 * k. link } reading: { link } token: 'c' , k printString.
		link := self publishAtB: #publishLink:holding: with: { 2 * k - 1. link } reading: { link } token: 'm' , k printString ].
	leader := self leader.
	(#(1 2 3) reject: [ :each | each = leader ]) do: [ :each | self fault: { #slowAcks. each. self slowAckTicks } asReadOnlyCopy ].
	mark := (self ask: #fetchLog) size.
	key := Tessera attemptOn: secondTarget reading: { link } testing: #() requestId: (bob requestId: 'key') send: #sumAlong: withArguments: { link } attempt: 1.
	replies := { self deliver: key toSecondGroupHome: second home }.
	memory := OrderedCollection new.
	waited := 0.
	[ replies first size > 0 or: [ waited >= 30000 ] ] whileFalse: [
		self runFor: 50.
		waited := waited + 50.
		sample := self parkedMemoryAtA.
		sample ifNotNil: [ memory addAll: sample ] ].
	self runUntilDecided: replies.
	response := replies first next.
	self assert: (response notNil and: [ response isCommitted ]) description: 'the key did not commit: ' , response printString.
	self assert: 120 equals: response result.
	self assert: 1 equals: self requestsToB size.
	holds := self holdsAtA select: [ :each | (each at: 8) = (self digestOf: key) ].
	self assert: 1 equals: (holds count: [ :each | (each at: 6) = #awaitingPublication ]).
	self assert: memory notEmpty description: 'the key never gave up its place to await publication'.
	self assert: (memory allSatisfy: [ :each | (each at: 2) <= 1 and: [ (each at: 3) <= 1 ] ]) description: 'kept more than one revision or OID: ' , memory asArray printString.
	revision := ((self askSecondGroupHome: second home selector: #answerRecords) detect: [ :each | (each at: 2) = configuration home ]) at: 5.
	log := self ask: #fetchLog.
	ofB := ((mark + 1 to: log size) collect: [ :index | log at: index ]) select: [ :each | (each at: 2) = #fetch and: [ (each at: 6) > 0 and: [ (TesseraOids homeOf: (each at: 5)) = configuration home ] ] ].
	order := OrderedCollection new.
	ofB do: [ :each | (order includes: (each at: 5)) ifFalse: [ order add: (each at: 5) ] ].
	self assert: link oid equals: (ofB first at: 5).
	self assert: 0 equals: (ofB first at: 7).
	self assert: lagging equals: (ofB first at: 4) first.
	(ofB copyFrom: 2 to: ofB size) do: [ :each | self assert: revision equals: (each at: 7) ].
	members := (ofB collect: [ :each | each at: 5 ]) asSet.
	self assert: 8 equals: members size.
	self assert: 8 * 2 + 1 = ofB size description: 'fetches of B, { time. member. supplier. least revision } each, lagging ' , lagging printString , ': ' , (ofB collect: [ :each | { each first. order indexOf: (each at: 5). (each at: 4) first. each at: 7 } ]) asArray printString.
	Transcript show: 'a chain behind a lagging replica, L2301: B awaited once (1 request); while parked the key kept at most ' , (memory inject: 0 into: [ :most :each | most max: (each at: 2) ]) printString , ' revision and ' , (memory inject: 0 into: [ :most :each | most max: (each at: 3) ]) printString , ' OID awaited (' , memory size printString , ' samples); ' , (ofB size - 1) printString , ' fetches of B''s 8 members named the answer''s revision ' , revision printString , ', each declined by the lagging replica and answered by another; committed ' , response result printString; cr
]

{ #category : #running }
TesseraChainBehindALaggingReplicaTest >> timing [
	"Cases of mine slow every acknowledgment by seconds, and the group's leader must stay (patientTiming)."
	^ self patientTiming
]
