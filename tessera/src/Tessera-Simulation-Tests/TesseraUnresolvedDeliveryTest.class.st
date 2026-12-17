"The outbox lifecycle with a test recipient without atomic idempotency (TESSERA §6.4.2 L1636, §6.4.1 L1616, §6.4.5 L1781; TM6's slice 6h2; the ground is TesseraDispatchCase's): the journal authorizes at most one attempt at a time, and an attempt whose outcome is unknown — a lost reply, or one a crashed leader recorded and never made — leaves the item UnresolvedDelivery, blind retry suspended, until the test as the operator reconciles it: resolving it with its own evidence, or authorizing one further attempt, which the leader learns by looking the item up every 5 s."
Class {
	#name : #TesseraUnresolvedDeliveryTest,
	#superclass : #TesseraDispatchCase,
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #running }
TesseraUnresolvedDeliveryTest >> recipientMode [
	"A recipient without atomic idempotency: every create makes an order (§6.4.2 L1636)."
	^ #nonIdempotent
]

{ #category : #helpers }
TesseraUnresolvedDeliveryTest >> stateEverywhere [
	"The state of the one outbox item at each replica, or nil where it is compacted."
	^ (1 to: 3) collect: [ :node | (self statesAt: node) ifEmpty: [ nil ] ifNotEmpty: [ :states | states first at: 2 ] ]
]

{ #category : #tests }
TesseraUnresolvedDeliveryTest >> testAnAttemptANewLeaderDidNotMakeIsUnresolved [
	"The leader crashes after it commits Dispatching 1 and before it dispatches (crash point #afterDispatching). The new leader reports the attempt's outcome unknown, and for a recipient without idempotency the item is UnresolvedDelivery 1 (§6.4.2 L1636: a lease or a leader ending does not show that an earlier packet cannot arrive). The operator finds no order and authorizes one further attempt, which makes the one order."
	| sale id old |
	old := self leader.
	self arm: #afterDispatching at: old.
	self assert: (self replenish: 2 token: 'r1') isCommitted.
	sale := self sell: 's1'.
	self assert: sale isCommitted.
	id := (self effectIdsOf: sale) first.
	self runFor: 12000.
	self deny: (self isUp: old).
	self assert: ((self statesAt: self leader) collect: [ :each | each at: 2 ]) asArray equals: #(#unresolvedDelivery).
	self assert: (self ordersOf: id) isEmpty.
	self reconcile: id as: #another.
	self fault: { #restart. old } asReadOnlyCopy.
	self runFor: 7000.
	self assert: self stateEverywhere asArray equals: #(nil nil nil).
	self assert: (self ordersOf: id) size equals: 1.
	self assert: self codesOfControls equals: #(1 2 4 2 3 5).
	self assert: self digests asSet size equals: 1
]

{ #category : #tests }
TesseraUnresolvedDeliveryTest >> testAnUnknownOutcomeIsUnresolvedUntilTheOperatorResolvesIt [
	"§6.4.2 L1636: the recipient makes the order and its reply is lost; the outcome unknown, the item is UnresolvedDelivery 1 and no further attempt is made while it waits — the leader only looks it up —; the operator resolves it with its own evidence (§6.4.5 L1781), and the leader, finding it resolved, resolves and compacts the item: one order, one attempt."
	| id record |
	id := self unresolvedSale.
	self assert: (self journalRecordOf: id) first equals: #unresolved.
	self assert: (self ordersOf: id) size equals: 1.
	self runFor: 12000.
	self assert: self stateEverywhere asArray equals: #(#unresolvedDelivery #unresolvedDelivery #unresolvedDelivery).
	self assert: ((self journalRecordOf: id) at: 2) = 1 description: 'no blind retry'.
	self reconcile: id as: #resolve.
	self runFor: 7000.
	self assert: self stateEverywhere asArray equals: #(nil nil nil).
	record := self journalRecordOf: id.
	self assert: record first equals: #acknowledged.
	self assert: record last first equals: #reconciled.
	self assert: (self ordersOf: id) size equals: 1.
	self assert: self codesOfControls equals: #(1 2 4 3 5).
	self assert: self digests asSet size equals: 1
]

{ #category : #tests }
TesseraUnresolvedDeliveryTest >> testTheOperatorAuthorizesOneFurtherAttempt [
	"§6.4.1 L1616: reconciliation may authorize one further attempt; the leader, finding the item retryable, has it authorized and dispatched again — a second order, the operator's decision for a recipient without idempotency —, then resolved and compacted."
	| id record |
	id := self unresolvedSale.
	self reconcile: id as: #another.
	self runFor: 7000.
	self assert: self stateEverywhere asArray equals: #(nil nil nil).
	record := self journalRecordOf: id.
	self assert: record first equals: #acknowledged.
	self assert: (record at: 2) equals: 2.
	self assert: (self ordersOf: id) size equals: 2.
	self assert: self codesOfControls equals: #(1 2 4 2 3 5).
	self assert: self digests asSet size equals: 1
]

{ #category : #helpers }
TesseraUnresolvedDeliveryTest >> unresolvedSale [
	"A sale whose reply the recipient loses: its item ends UnresolvedDelivery at every replica. Answers its effect ID."
	| sale |
	self fault: #(#recipient #loseReply).
	self assert: (self replenish: 2 token: 'r1') isCommitted.
	sale := self sell: 's1'.
	self assert: sale isCommitted.
	self runFor: 3000.
	self assert: self stateEverywhere asArray equals: #(#unresolvedDelivery #unresolvedDelivery #unresolvedDelivery).
	^ (self effectIdsOf: sale) first
]

{ #category : #tests }
TesseraUnresolvedDeliveryTest >> testAnAmbiguousAnswerAcrossAChangeOfLeaderIsNotRetried [
	"§7.6 L2654, the ambiguous non-idempotent recipient (§6.4.2 L1636: 'A crash, timeout, or ambiguous response produces UnresolvedDelivery(effectId) and suspends blind retry'; TM6's slice 6j): the recipient makes the order and answers ambiguously. The item is UnresolvedDelivery 1, and the leader then crashes: the new leader, which finds the attempt at the journal, makes no further one, concurrent or replacing, while the item waits for reconciliation. The recipient holds the one order."
	| sale id old |
	self fault: #(#recipient #ambiguous).
	self assert: (self replenish: 2 token: 'r1') isCommitted.
	sale := self sell: 's1'.
	self assert: sale isCommitted.
	id := (self effectIdsOf: sale) first.
	self runFor: 3000.
	self assert: (self journalRecordOf: id) first equals: #unresolved.
	old := self leader.
	self fault: { #crash. old } asReadOnlyCopy.
	self runFor: 6000.
	self fault: { #restart. old } asReadOnlyCopy.
	self runFor: 6000.
	self assert: self stateEverywhere asArray equals: #(#unresolvedDelivery #unresolvedDelivery #unresolvedDelivery).
	self assert: ((self journalRecordOf: id) at: 2) = 1 description: 'one attempt authorized, no blind retry across the change of leader'.
	self assert: (self ordersOf: id) size equals: 1.
	self assert: ((self ask: #log) count: [ :each | (each at: 2) = #dispatch and: [ (each at: 4) = #recipient ] ]) equals: 1
]
