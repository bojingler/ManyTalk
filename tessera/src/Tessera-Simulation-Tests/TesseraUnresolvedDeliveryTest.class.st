"The outbox lifecycle with a test recipient without atomic idempotency (TESSERA §6.4.2 L1646, §6.4.1 L1624, §6.4.5 L1793; TM6's slice 6h2; the ground is TesseraDispatchCase's): the journal authorizes at most one attempt at a time, and an attempt whose outcome is unknown — a lost reply, or one a crashed leader recorded and never made — leaves the item UnresolvedDelivery, blind retry suspended, until the test as the operator reconciles it: resolving it on the order it finds, or, once it has established that none was made and none can still arrive, resolving it as not ordered or authorizing one further attempt (L1648; TM6's slices 6n and 6o). The leader learns the decision by looking the item up every 5 s."
Class {
	#name : #TesseraUnresolvedDeliveryTest,
	#superclass : #TesseraDispatchCase,
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #running }
TesseraUnresolvedDeliveryTest >> recipientMode [
	"A recipient without atomic idempotency: every create makes an order (§6.4.2 L1646)."
	^ #nonIdempotent
]

{ #category : #helpers }
TesseraUnresolvedDeliveryTest >> stateEverywhere [
	"The state of the one outbox item at each replica, or nil where it is compacted."
	^ (1 to: 3) collect: [ :node | (self statesAt: node) ifEmpty: [ nil ] ifNotEmpty: [ :states | states first at: 2 ] ]
]

{ #category : #tests }
TesseraUnresolvedDeliveryTest >> testAnAttemptANewLeaderDidNotMakeIsUnresolved [
	"The leader crashes after it commits Dispatching 1 and before it dispatches (crash point #afterDispatching). The new leader reports the attempt's outcome unknown, and for a recipient without idempotency the item is UnresolvedDelivery 1 (§6.4.2 L1646: a lease or a leader ending does not show that an earlier packet cannot arrive). The operator finds no order and authorizes one further attempt, which makes the one order."
	| sale id old |
	old := self leader.
	self arm: #afterDispatching at: old.
	self assert: (self replenish: 2 token: 'r1') isCommitted.
	sale := self sell: 's1'.
	self assert: sale isCommitted.
	id := (self effectIdsOf: sale) first.
	self runFor: 12000.
	self deny: (self isUp: old).
	self assert: ((self statesAt: self leader) collect: [ :each | each at: 2 ]) asArray equals: #(#unresolvedDelivery) asArray.
	self assert: (self ordersOf: id) isEmpty.
	self reconcile: id as: #another.
	self fault: { #restart. old } asReadOnlyCopy.
	self runFor: 7000.
	self assert: self stateEverywhere asArray equals: #(nil nil nil) asArray.
	self assert: (self ordersOf: id) size equals: 1.
	self assert: self codesOfControls equals: #(1 2 4 2 3 5) asArray.
	self assert: self digests asSet size equals: 1
]

{ #category : #tests }
TesseraUnresolvedDeliveryTest >> testAnUnknownOutcomeIsUnresolvedUntilTheOperatorResolvesIt [
	"§6.4.2 L1646: the recipient makes the order and its reply is lost; the outcome unknown, the item is UnresolvedDelivery 1 and no further attempt is made while it waits — the leader only looks it up —; the operator resolves it with its own evidence (§6.4.5 L1793), and the leader, finding it resolved, resolves and compacts the item: one order, one attempt."
	| id record |
	id := self unresolvedSale.
	self assert: (self journalRecordOf: id) first equals: #unresolved.
	self assert: (self ordersOf: id) size equals: 1.
	self runFor: 12000.
	self assert: self stateEverywhere asArray equals: #(#unresolvedDelivery #unresolvedDelivery #unresolvedDelivery) asArray.
	self assert: ((self journalRecordOf: id) at: 2) = 1 description: 'no blind retry'.
	self reconcile: id as: #resolve.
	self runFor: 7000.
	self assert: self stateEverywhere asArray equals: #(nil nil nil) asArray.
	record := self journalRecordOf: id.
	self assert: record first equals: #acknowledged.
	self assert: record last first equals: #reconciled.
	self assert: (self ordersOf: id) size equals: 1.
	self assert: self codesOfControls equals: #(1 2 4 3 5) asArray.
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
	self assert: self stateEverywhere asArray equals: #(#unresolvedDelivery #unresolvedDelivery #unresolvedDelivery) asArray.
	^ (self effectIdsOf: sale) first
]

{ #category : #tests }
TesseraUnresolvedDeliveryTest >> testAnAmbiguousAnswerAcrossAChangeOfLeaderIsNotRetried [
	"§7.6 L2669, the ambiguous non-idempotent recipient (§6.4.2 L1646: 'A crash, timeout, or ambiguous response produces UnresolvedDelivery(effectId) and suspends blind retry'; TM6's slice 6j): the recipient makes the order and answers ambiguously. The item is UnresolvedDelivery 1, and the leader then crashes: the new leader, which finds the attempt at the journal, makes no further one, concurrent or replacing, while the item waits for reconciliation. The recipient holds the one order."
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
	self assert: self stateEverywhere asArray equals: #(#unresolvedDelivery #unresolvedDelivery #unresolvedDelivery) asArray.
	self assert: ((self journalRecordOf: id) at: 2) = 1 description: 'one attempt authorized, no blind retry across the change of leader'.
	self assert: (self ordersOf: id) size equals: 1.
	self assert: ((self ask: #log) count: [ :each | (each at: 2) = #dispatch and: [ (each at: 4) = #recipient ] ]) equals: 1
]

{ #category : #tests }
TesseraUnresolvedDeliveryTest >> testTheOperatorAuthorizesNoFurtherAttemptOverAnOrderMade [
	"§6.4.2 L1646 (v1.6's fifth draft): a further attempt is a safe next action only where reconciliation establishes that no attempt of the item made an order and that none can still arrive. The recipient makes the order and its reply is lost, the item UnresolvedDelivery 1. The operator finds the order and authorizes no further attempt, the journal not asked (TesseraWorldDispatch findingAgainstAnotherAttemptOf:); it resolves the item instead (§6.4.5 L1793), and the leader resolves and compacts it: one order, one attempt. Until the fifth draft this case authorized the further attempt and showed its second order as the operator's decision."
	| id |
	id := self unresolvedSale.
	self reconcile: id as: #another.
	self runFor: 10.
	self assert: (self notAuthorizedOf: id) asArray equals: #(#orderMade) asArray.
	self assert: (self journalRecordOf: id) first equals: #unresolved.
	self assert: ((self journalRecordOf: id) at: 2) equals: 1.
	self reconcile: id as: #resolve.
	self runFor: 7000.
	self assert: self stateEverywhere asArray equals: #(nil nil nil) asArray.
	self assert: (self ordersOf: id) size equals: 1.
	self assert: self codesOfControls equals: #(1 2 4 3 5) asArray.
	self assert: self digests asSet size equals: 1
]

{ #category : #tests }
TesseraUnresolvedDeliveryTest >> testAFurtherAttemptWaitsUntilNoneCanStillArrive [
	"§6.4.2 L1646 (v1.6's fifth draft), 'none in flight': the leader's call to the recipient is held on its way for 20 seconds and the leader crashes before its answer. The new leader, which does not know whether the attempt arrived, reports it unknown, and the item is UnresolvedDelivery 1 (§6.4.2: a leader ending does not show that an earlier packet cannot arrive). The operator finds no order, but the call on its way, and authorizes nothing; once the call has arrived and made the order, it finds the order, again authorizes nothing, and resolves the item: one order."
	| sale id old |
	self assert: (self replenish: 2 token: 'r1') isCommitted.
	self fault: #(#journal #unavailable).
	sale := self sell: 's1'.
	self assert: sale isCommitted.
	id := (self effectIdsOf: sale) first.
	self fault: #(#recipient #holdNext 20000).
	self fault: #(#journal #available).
	old := self leader.
	self runUntil: #journal answered: #authorize:.
	self runFor: 100.
	self fault: { #crash. old } asReadOnlyCopy.
	self runFor: 12000.
	self assert: ((self statesAt: self leader) collect: [ :each | each at: 2 ]) asArray equals: #(#unresolvedDelivery) asArray.
	self assert: (self ordersOf: id) isEmpty.
	self reconcile: id as: #another.
	self runFor: 10.
	self assert: (self notAuthorizedOf: id) asArray equals: #(#callInFlight) asArray.
	self runFor: 10000.
	self assert: (self ordersOf: id) size equals: 1.
	self reconcile: id as: #another.
	self runFor: 10.
	self assert: (self notAuthorizedOf: id) asArray equals: #(#callInFlight #orderMade) asArray.
	self reconcile: id as: #resolve.
	self fault: { #restart. old } asReadOnlyCopy.
	self runFor: 12000.
	self assert: self stateEverywhere asArray equals: #(nil nil nil) asArray.
	self assert: (self ordersOf: id) size equals: 1.
	self assert: self digests asSet size equals: 1
]

{ #category : #tests }
TesseraUnresolvedDeliveryTest >> testAResolutionAsNotOrderedWaitsUntilNoneCanStillArrive [
	"§6.4.2 L1648 (v1.6's eighth draft): 'A resolution stating that no order was made needs the finding above that a further attempt needs, since an attempt that arrived after it would make the order that it denies'. The leader's call to the recipient is held on its way for 20 seconds and the leader crashes before its answer; the item is UnresolvedDelivery 1. The operator finds no order, but the call on its way, and resolves nothing, the journal not asked. Once the call has arrived and made the order, the operator resolves the item on the order it finds, which needs no such finding: one order, one attempt."
	| sale id old |
	self assert: (self replenish: 2 token: 'r1') isCommitted.
	self fault: #(#journal #unavailable).
	sale := self sell: 's1'.
	self assert: sale isCommitted.
	id := (self effectIdsOf: sale) first.
	self fault: #(#recipient #holdNext 20000).
	self fault: #(#journal #available).
	old := self leader.
	self runUntil: #journal answered: #authorize:.
	self runFor: 100.
	self fault: { #crash. old } asReadOnlyCopy.
	self runFor: 12000.
	self assert: ((self statesAt: self leader) collect: [ :each | each at: 2 ]) asArray equals: #(#unresolvedDelivery) asArray.
	self assert: (self ordersOf: id) isEmpty.
	self reconcile: id as: #resolve.
	self runFor: 10.
	self assert: (self notResolvedOf: id) asArray equals: #(#callInFlight) asArray.
	self assert: (self journalRecordOf: id) first equals: #unresolved.
	self runFor: 10000.
	self assert: (self ordersOf: id) size equals: 1.
	self reconcile: id as: #resolve.
	self fault: { #restart. old } asReadOnlyCopy.
	self runFor: 12000.
	self assert: (self notResolvedOf: id) size equals: 1.
	self assert: (self journalRecordOf: id) last last equals: 'reconciled by the test: ordered' utf8Encoded.
	self assert: self stateEverywhere asArray equals: #(nil nil nil) asArray.
	self assert: (self ordersOf: id) size equals: 1.
	self assert: self digests asSet size equals: 1
]

{ #category : #tests }
TesseraUnresolvedDeliveryTest >> testAnAttemptNeverSentIsResolvedAsNotOrdered [
	"§6.4.2 L1648 (v1.6's eighth draft): the leader crashes after it commits Dispatching 1 and before it dispatches (crash point #afterDispatching), and the new leader takes the item to UnresolvedDelivery 1. The operator finds no order, no call on its way and no authorization held, its holder's process ended, and resolves the item as not ordered; the leader learns it by lookup and compacts the item. The old leader's return sends nothing: no order is ever made, as the resolution states."
	| sale id old |
	old := self leader.
	self arm: #afterDispatching at: old.
	self assert: (self replenish: 2 token: 'r1') isCommitted.
	sale := self sell: 's1'.
	self assert: sale isCommitted.
	id := (self effectIdsOf: sale) first.
	self runFor: 12000.
	self deny: (self isUp: old).
	self assert: ((self statesAt: self leader) collect: [ :each | each at: 2 ]) asArray equals: #(#unresolvedDelivery) asArray.
	self reconcile: id as: #resolve.
	self fault: { #restart. old } asReadOnlyCopy.
	self runFor: 12000.
	self assert: (self notResolvedOf: id) isEmpty.
	self assert: (self journalRecordOf: id) last last equals: 'reconciled by the test: notOrdered' utf8Encoded.
	self assert: self stateEverywhere asArray equals: #(nil nil nil) asArray.
	self assert: (self ordersOf: id) isEmpty.
	self assert: self codesOfControls equals: #(1 2 4 3 5) asArray.
	self assert: self digests asSet size equals: 1
]
