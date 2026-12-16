"§7.3's drain test repeated with a delivery left unresolved (TESSERA L2487; TM6's slice 6h2; the ground is TesseraDispatchCase's): a recipient without idempotency loses a reply, so the item is UnresolvedDelivery; the journal is made unavailable and sales fill the outbox quota; then, for a span of 190 seconds — at least three T_retire and two certification intervals as the run sets them, T_retire scaled to Appendix A's least, 60 seconds, the certification interval to 60 seconds, the tick interval and the inclusion lag bound with them, as a gate run may and must report —, item 3 holds throughout while completions retire and a closed session is compacted; then the journal recovers, the test as the operator resolves the delivery, and item 4 holds."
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
	"T_retire at its least, 60 s, and the intervals with it (Appendix A; a gate run scales them and reports them)."
	^ (((super configure: aConfiguration)
		withTicksOf: 6400000 rateBound: 101 / 100)
		withRetirementAfter: 60000000 inclusionLag: 12800000)
		withCertificationEvery: 60000000 count: 1024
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
	"§7.3 L2487: an UnresolvedDelivery left unresolved for a span of at least three T_retire and two certification intervals; item 3 holds throughout, completions are retired and sessions compacted within it while the delivery stays unresolved; then it is resolved through the test reconciliation interface, and item 4 holds."
	| unresolved var count var refused carol retirementsBefore compactionsBefore |
	self fault: #(#recipient #loseReply).
	self assert: (self replenish: 20 token: 'r0') isCommitted.
	unresolved := (self effectIdsOf: (self sell: 's1')) first.
	self runFor: 3000.
	self assert: ((self statesAt: self leader) collect: [ :each | each at: 2 ]) asArray equals: #(#unresolvedDelivery).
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
	1 to: 4 do: [ :round |
		self itemThreeHoldsWith: round printString.
		self runFor: 47500 ].
	self assert: (self codesOf: 74) > retirementsBefore description: 'completions retired within the span'.
	self assert: (self codesOf: 76) > compactionsBefore description: 'a closed session compacted within the span'.
	self assert: (self journalRecordOf: unresolved) first equals: #unresolved.
	self assert: ((self statesAt: self leader) detect: [ :each | each first = unresolved ]) last = 1 description: 'still UnresolvedDelivery 1'.
	self fault: #(#journal #available).
	self reconcile: unresolved as: #resolve.
	self runFor: 12000.
	(1 to: 3) do: [ :node | self assert: (self statesAt: node) isEmpty description: 'every item compacted at every replica' ].
	self assert: (self sell: refused) isCommitted.
	self runFor: 2000.
	self assert: self digests asSet size equals: 1
]

{ #category : #running }
TesseraUnresolvedDrainTest >> timing [
	"Raft × 10: elections after 1.5 to 3 seconds, heartbeats every half second, so that a span of three minutes costs a tenth of the events (TesseraLeaseTest takes it × 100)."
	^ #(1500 3000 500 64)
]

{ #category : #running }
TesseraUnresolvedDrainTest >> electionTicks [
	"Long enough for a leader under the slower timing."
	^ 20000
]
