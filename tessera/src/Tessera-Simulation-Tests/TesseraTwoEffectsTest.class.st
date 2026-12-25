"§7.6 L2670, two effects in one request (TM6's slice 6j; the ground is TesseraDispatchCase's, an idempotent test recipient): with the journal unavailable, a request whose completion enqueues two instructions commits (stock-1's sellOneFor:andOneFor:, the history format's version 10); its result is retired, its session closed and compacted, a later checkpoint replaces the one that included it and the voters' logs are compacted past it, and the leader fails over. Once the journal is back, the new leader registers the original complete association — the key, its binding, both instructions in order, from the outbox items alone (§6.4.1 L1604, L1632: 'The outbox remains pending and independently recoverable, including after result or session retirement') — and dispatches both, each to one order. T_retire is Appendix A's least for a gate run, 60 seconds, the intervals with it in proportion, Raft ten times slower than the port's default (as TesseraUnresolvedDrainTest)."
Class {
	#name : #TesseraTwoEffectsTest,
	#superclass : #TesseraDispatchCase,
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #running }
TesseraTwoEffectsTest >> configure: aConfiguration [
	"T_retire 60 seconds, the tick interval 6.4 seconds, the inclusion lag bound 12.8 seconds, the certification interval 60 seconds (Appendix A scaled as a gate run may, reported)."
	^ (((super configure: aConfiguration)
		withTicksOf: 6400000 rateBound: 101 / 100)
		withRetirementAfter: 60000000 inclusionLag: 12800000)
		withCertificationEvery: 60000000 count: 1024
]

{ #category : #running }
TesseraTwoEffectsTest >> timing [
	"Raft × 10: elections after 1.5 to 3 seconds, heartbeats every half second."
	^ #(1500 3000 500 64)
]

{ #category : #running }
TesseraTwoEffectsTest >> electionTicks [
	"Long enough for a leader under the slower timing."
	^ 20000
]

{ #category : #helpers }
TesseraTwoEffectsTest >> codesOf: aRecordCode [
	"How many committed entries carry a record of aRecordCode (TesseraHomeEntries)."
	^ ((self ask: #committedLog) select: [ :each | (TesseraTce decode: each payload) first = aRecordCode ]) size
]

{ #category : #helpers }
TesseraTwoEffectsTest >> runUntil: aBlock within: someTicks [
	"Run a second at a time until aBlock answers true, at most someTicks; answers whether it did."
	| deadline var done |
	deadline := self now + someTicks.
	done := aBlock value.
	[ done not and: [ self now < deadline ] ] whileTrue: [
		self runFor: 1000.
		done := aBlock value ].
	^ done
]

{ #category : #tests }
TesseraTwoEffectsTest >> testTwoEffectsAreRegisteredWholeAfterRetirementCompactionAndFailover [
	"§7.6 L2670: commit with the journal unavailable, retire the result, close and compact the session, replace its checkpoint, compact, fail over, restore the journal's availability, then register the original complete association: both instructions, under the key and binding of the request, and one order for each."
	| dave attempt sale ids index retirements compactions old bytes association |
	self fault: #(#journal #unavailable).
	self assert: (self replenish: 5 token: 'r0') isCommitted.
	dave := TesseraSession issuedBy: authority to: 'dave' utf8Encoded.
	attempt := self attempt: #sellOneFor:andOneFor: with: #('p-a' 'p-b') token: 'p1' session: dave attempt: 1.
	sale := self submit: attempt at: self leader.
	self assert: sale isCommitted.
	self assert: sale result equals: 3.
	ids := self effectIdsOf: sale.
	self assert: ids size equals: 2.
	index := ((self ask: #committedLog) select: [ :each | each type = #mutationCompletion ]) last index.
	self assert: (self close: dave closeRequest at: self leader) kind equals: #closed.
	retirements := self codesOf: 74.
	compactions := self codesOf: 76.
	self assert: (self runUntil: [ (self codesOf: 74) > retirements and: [ (self codesOf: 76) > compactions ] ] within: 150000) description: 'the result retired and the session compacted'.
	self assert: (self submit: (self attempt: #replenish: with: #(1) token: 'r1' session: alice attempt: 1) at: self leader) isCommitted.
	self assert: (self runUntil: [ (self bases count: [ :each | (each at: 2) > index ]) >= 2 ] within: 30000) description: 'a later checkpoint replaced the one that included it, and the logs were compacted past it'.
	self assert: ((self statesAt: self leader) collect: [ :each | each at: 2 ]) asArray equals: #(#pending #pending) asArray.
	old := self leader.
	self fault: { #crash. old } asReadOnlyCopy.
	self runFor: 8000.
	self deny: self leader = old.
	self fault: #(#journal #available).
	self runFor: 10000.
	bytes := (world request: #registrationOf: with: ids first) observation value.
	self assert: bytes notNil.
	association := TesseraTce decode: bytes.
	self assert: ((association at: 6) collect: [ :each | each at: 2 ]) asArray equals: ids asArray.
	self assert: ((association at: 6) collect: [ :each | each first ]) asArray equals: #(1 2) asArray.
	self assert: (TesseraTce encode: (association at: 3)) equals: attempt binding.
	ids do: [ :each |
		self assert: (self ordersOf: each) size equals: 1.
		self assert: (self journalRecordOf: each) first equals: #acknowledged ].
	self fault: { #restart. old } asReadOnlyCopy.
	self runFor: 6000.
	(1 to: 3) do: [ :node | self assert: (self statesAt: node) isEmpty description: 'both items compacted at every replica' ].
	self assert: self digests asSet size equals: 1
]
