"§7.3's drain test repeated with a delivery left unresolved (TESSERA L2507; TM6's slice 6h2; the ground is TesseraDispatchCase's): a recipient without idempotency loses a reply, so the item is UnresolvedDelivery; the journal is made unavailable and sales fill the outbox quota; then, for a span of rounds of 19/24 of T_retire each, item 3 holds at each round while completions retire and a closed session is compacted; then the journal recovers, the test as the operator resolves the delivery, and item 4 holds (runTheRepeat). T_retire is Appendix A's least for a gate run, 60 seconds, the certification interval 60 seconds, the tick interval and the inclusion lag bound with them (6.4 and 12.8 seconds), as a gate run may and must report; Raft runs ten times slower than the port's default. The gate run apart from the suites, gateRunAtTheLeastRetireTime, holds the delivery unresolved for four rounds, 190 simulated seconds — three T_retire and three certification intervals, as L2507 asks; the suites' case for two rounds, 1.58 T_retire, enough for the retirement and the compaction within the span: the elapsed-time ledger's work over three T_retire passes a test's step budget."
Class {
	#name : #TesseraUnresolvedDrainTest,
	#superclass : #TesseraDispatchCase,
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #helpers }
TesseraUnresolvedDrainTest >> codesOf: aRecordCode [
	"How many committed entries carry a record of aRecordCode (TesseraHomeEntries)."
	^ ((self ask: #committedLog) select: [ :each | (TesseraTce decode: each payload) first = aRecordCode ]) size
]

{ #category : #running }
TesseraUnresolvedDrainTest >> configure: aConfiguration [
	"T_retire as retireMicros says, and the intervals with it in proportion — the tick interval a ninth-odd of it, the inclusion lag bound a fifth, the certification interval equal to it (Appendix A; a gate run scales them and reports them)."
	^ (((super configure: aConfiguration)
		withTicksOf: self retireMicros * 8 // 75 rateBound: 101 / 100)
		withRetirementAfter: self retireMicros inclusionLag: self retireMicros * 16 // 75)
		withCertificationEvery: self retireMicros count: 1024
]

{ #category : #helpers }
TesseraUnresolvedDrainTest >> itemThreeHoldsWith: aToken [
	"§7.3 item 3: a mutation without effects, one whose condition for an effect is false, a strict read and a retry lookup go on (aToken names the round)."
	self assert: (self replenish: 0 token: 'r' , aToken) isCommitted.
	self assert: (self submit: (self attempt: #replenish:reorderingBelow: with: #(0 0) token: 'q' , aToken session: alice attempt: 1) at: self leader) isCommitted.
	self assert: (self queryAt: self leader selector: #count with: #()) result isInteger.
	self assert: (self lookUpSale: 's1') kind ~= #unrecorded
]

{ #category : #running }
TesseraUnresolvedDrainTest >> recipientMode [
	^ #nonIdempotent
]

{ #category : #tests }
TesseraUnresolvedDrainTest >> testTheDrainTestWithADeliveryLeftUnresolved [
	"§7.3 L2507 in the suites: a span of two rounds, 1.58 T_retire (rounds), in which completions retire and a closed session is compacted while the delivery stays unresolved. The span of §7.3's three T_retire is gateRunAtTheLeastRetireTime, apart from the suites."
	self runTheRepeat
]

{ #category : #running }
TesseraUnresolvedDrainTest >> timing [
	"Raft × 10: elections after 1.5 to 3 seconds, heartbeats every half second, fewer events in a span of minutes while the followers still learn a commit within a second."
	^ #(1500 3000 500 64)
]

{ #category : #running }
TesseraUnresolvedDrainTest >> electionTicks [
	"Long enough for a leader under the slower timing."
	^ 20000
]

{ #category : #running }
TesseraUnresolvedDrainTest >> retireMicros [
	"T_retire: Appendix A's least for a gate run, 60 seconds."
	^ 60000000
]

{ #category : #helpers }
TesseraUnresolvedDrainTest >> runTheRepeat [
	"§7.3 L2507: an UnresolvedDelivery left unresolved for a span of rounds of 19/24 of T_retire each (rounds: four in the gate run, 3.17 T_retire and three certification intervals; two in the suites); item 3 holds at each round, completions are retired and sessions compacted within the span while the delivery stays unresolved; then it is resolved through the test reconciliation interface, and item 4 holds. The followers learn the last commit at the next heartbeat, 5 seconds under this timing, before the digests are compared."
	| unresolved var count var refused carol retirementsBefore compactionsBefore round |
	round := self retireMicros // 1000 * 19 // 24.
	self fault: #(#recipient #loseReply).
	self assert: (self replenish: 20 token: 'r0') isCommitted.
	unresolved := (self effectIdsOf: (self sell: 's1')) first.
	self runFor: 3000.
	self assert: ((self statesAt: self leader) collect: [ :each | each at: 2 ]) asArray equals: #(#unresolvedDelivery) asArray.
	self fault: #(#journal #unavailable).
	count := 1.
	refused := nil.
	[ refused isNil and: [ count < 20 ] ] whileTrue: [ | token response |
		count := count + 1.
		token := 's' , count printString.
		response := self sell: token.
		response isCommitted ifFalse: [ refused := token ] ].
	self assert: refused notNil description: 'the quota was reached'.
	carol := TesseraSession issuedBy: authority to: 'carol' utf8Encoded.
	self assert: (self submit: (self attempt: #replenish: with: #(0) token: 'c1' session: carol attempt: 1) at: self leader) isCommitted.
	self assert: (self close: carol closeRequest at: self leader) kind equals: #closed.
	retirementsBefore := self codesOf: 74.
	compactionsBefore := self codesOf: 76.
	1 to: self rounds do: [ :each |
		self itemThreeHoldsWith: each printString.
		self runFor: round ].
	self assert: (self codesOf: 74) > retirementsBefore description: 'completions retired within the span'.
	self assert: (self codesOf: 76) > compactionsBefore description: 'a closed session compacted within the span'.
	self assert: (self journalRecordOf: unresolved) first equals: #unresolved.
	self assert: ((self statesAt: self leader) detect: [ :each | each first = unresolved ]) last = 1 description: 'still UnresolvedDelivery 1'.
	self fault: #(#journal #available).
	self reconcile: unresolved as: #resolve.
	self runFor: 12000.
	(1 to: 3) do: [ :node | self assert: (self statesAt: node) isEmpty description: 'every item compacted at every replica' ].
	self assert: (self sell: refused) isCommitted.
	self runFor: 6000.
	self assert: self digests asSet size equals: 1
]

{ #category : #'gate runs' }
TesseraUnresolvedDrainTest >> gateRunAtTheLeastRetireTime [
	"§7.3 L2507 at Appendix A's least T_retire for a gate run, 60 seconds, the certification interval 60 seconds: a span of four rounds, 190 simulated seconds — three T_retire and three certification intervals —, past a test's step budget, so run apart from the suites: (self selector: #gateRunAtTheLeastRetireTime) setUp; gateRunAtTheLeastRetireTime, then tearDown. Answers { the span in simulated milliseconds. the milliseconds the run took }."
	| started |
	started := SystemClock monotonicMillis.
	self runTheRepeat.
	^ { self retireMicros // 1000 * 19 // 24 * self rounds. SystemClock monotonicMillis - started }
]

{ #category : #running }
TesseraUnresolvedDrainTest >> rounds [
	"The span's rounds, each 19/24 of T_retire: four in the gate run apart from the suites (gateRunAtTheLeastRetireTime), 3.17 T_retire and three certification intervals, as §7.3 L2507 asks; two in the suites, 1.58 T_retire, enough for completions to retire and a closed session to be compacted while the delivery stays unresolved — the elapsed-time ledger's ticks, checkpoints and retirements of three T_retire pass a test's step budget, whatever T_retire is scaled to, since what they cost goes with the cycles."
	^ self selector = #gateRunAtTheLeastRetireTime
		ifTrue: [ 4 ]
		ifFalse: [ 2 ]
]
