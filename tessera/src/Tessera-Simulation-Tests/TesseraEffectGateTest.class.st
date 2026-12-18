"§7.6's outbox lifecycle cases, L2654 to L2658, in the simulated world (TM6's slice 6j; decision T63; the ground is TesseraDispatchCase's, an idempotent test recipient): a failure injected at the home's commit, the registration, the authorization, the dispatch and the order's creation, after each of which every effect is dispatched to one durable order (§6.4.2 L1636) and every item compacted, at every replica alike (assertOneOrderEach:); concurrent dispatch, several requests' items in flight at once and one effect dispatched by a deposed leader and by its successor; and an attempt to replace the binding or the effect set of a journaled key, which the journal quarantines and which authorizes nothing (L1598), beside another binding under the key at the home, RequestIdConflict. The cases of a lost reply (L1633), of a crash between Dispatching and the dispatch and of a new leader taking up an earlier attempt are TesseraDispatchTest's; the recipient without idempotency is TesseraUnresolvedDeliveryTest's, the defect that marks an effect ID seen before it creates the order TesseraSeenBeforeCreateTest's, and two effects in one request through retirement, compaction and failover TesseraTwoEffectsTest's."
Class {
	#name : #TesseraEffectGateTest,
	#superclass : #TesseraDispatchCase,
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #helpers }
TesseraEffectGateTest >> runUntil: aTarget answered: anOperation [
	"Run a millisecond at a time until the world has answered a call of anOperation at aTarget (#journal or #recipient) other than #unavailable or #lost, at most 5 seconds: its log notes each call as { time. #dispatch. home. target. operation. arguments. answer }."
	| var looks var found |
	looks := 0.
	found := false.
	[ found not and: [ looks < 5000 ] ] whileTrue: [
		self runFor: 1.
		looks := looks + 1.
		found := (self ask: #log) anySatisfy: [ :each | (each at: 2) = #dispatch and: [ (each at: 4) = aTarget and: [ (each at: 5) = anOperation and: [ (#(#unavailable #lost) includes: each last first) not ] ] ] ] ].
	self assert: found description: 'the call was answered'
]

{ #category : #helpers }
TesseraEffectGateTest >> assertOneOrderEach: someEffectIds [
	"Every effect dispatched to one durable order at the recipient (§6.4.2 L1636), its journal record acknowledged, every item compacted at every replica, and the replicas' states alike."
	someEffectIds do: [ :each |
		self assert: (self ordersOf: each) size equals: 1.
		self assert: (self journalRecordOf: each) first equals: #acknowledged ].
	(1 to: 3) do: [ :node | self assert: (self statesAt: node) isEmpty description: 'every item compacted at every replica' ].
	self assert: self digests asSet size equals: 1
]

{ #category : #tests }
TesseraEffectGateTest >> testAFailureAtTheHomesCommit [
	"L2654, at the home's commit: the leader crashes once its sale's entry is proposed and before it applies it (crash point #beforeApply). The caller retries under the same key at the new leader: the sale completes once, whether the entry committed or not, its one item is registered, dispatched and compacted, and the recipient holds one order."
	| old retry ids |
	self assert: (self replenish: 5 token: 'r1') isCommitted.
	old := self leader.
	self arm: #beforeApply at: old.
	self sell: 's1'.
	self runFor: 5000.
	self deny: self leader = old.
	retry := self submit: (self attempt: #sellOneFor: with: #('s1') token: 's1' session: alice attempt: 2) at: self leader.
	self assert: retry isCommitted.
	ids := self effectIdsOf: retry.
	self assert: ids size equals: 1.
	self fault: { #restart. old } asReadOnlyCopy.
	self runFor: 5000.
	self assertOneOrderEach: ids.
	self assert: (self queryAt: self leader selector: #count with: #()) result equals: 4
]

{ #category : #tests }
TesseraEffectGateTest >> testAFailureAtTheRegistration [
	"L2654, at the registration: the journal is unavailable when the leader first registers the sale's association, and then loses the reply to a registration it made. Registering the same association again is idempotent (§6.4.1 L1598): the item is registered once, dispatched to one order and compacted."
	| sale ids |
	self assert: (self replenish: 5 token: 'r1') isCommitted.
	self fault: #(#journal #unavailable).
	sale := self sell: 's1'.
	self assert: sale isCommitted.
	ids := self effectIdsOf: sale.
	self fault: #(#journal #loseReply).
	self fault: #(#journal #available).
	self runFor: 12000.
	self assertOneOrderEach: ids.
	self assert: ((self ask: #log) count: [ :each | (each at: 2) = #dispatch and: [ (each at: 5) = #register: ] ]) >= 2 description: 'registered again after the failures'
]

{ #category : #tests }
TesseraEffectGateTest >> testAFailureAtTheAuthorization [
	"L2654, at the authorization: the reply to the first authorization is lost, which uses up its attempt's number. The leader asks again and dispatches under the attempt the journal then authorizes; the recipient holds one order, and the journal records the later attempt."
	| sale ids |
	self assert: (self replenish: 5 token: 'r1') isCommitted.
	self fault: #(#journal #unavailable).
	sale := self sell: 's1'.
	ids := self effectIdsOf: sale.
	self fault: #(#journal #available).
	self runUntil: #journal answered: #register:.
	self fault: #(#journal #loseReply).
	self runFor: 12000.
	self assertOneOrderEach: ids.
	self assert: ((self ask: #log) count: [ :each | (each at: 2) = #dispatch and: [ (each at: 5) = #authorize: ] ]) >= 2 description: 'authorized again after the lost reply'.
	self assert: ((self journalRecordOf: ids first) at: 2) >= 2
]

{ #category : #tests }
TesseraEffectGateTest >> testAFailureAtTheDispatchAndTheOrdersCreation [
	"L2654, at the dispatch and the order's creation: the recipient is unavailable when the authorized attempt reaches it, so no order is created, and the leader reports the attempt failed; the journal authorizes another under the same effect ID once the recipient is back, which creates the one order (§6.4.2 L1633)."
	| sale ids |
	self assert: (self replenish: 5 token: 'r1') isCommitted.
	self fault: #(#journal #unavailable).
	sale := self sell: 's1'.
	ids := self effectIdsOf: sale.
	self fault: #(#journal #available).
	self runUntil: #journal answered: #authorize:.
	self fault: #(#recipient #unavailable).
	self runFor: 2000.
	self assert: (self ordersOf: ids first) isEmpty description: 'no order while the recipient is away'.
	self fault: #(#recipient #available).
	self runFor: 12000.
	self assertOneOrderEach: ids
]

{ #category : #tests }
TesseraEffectGateTest >> testConcurrentDispatchOfManyRequests [
	"L2656, concurrent dispatch: four sales delivered in one instant while the journal is unavailable, then the journal back, so that their four keys are registered, authorized and dispatched while one another's calls are on their way: every delivery reaches the recipient before the first outcome is reported. Each effect is dispatched to one order, and every item is compacted."
	| responses ids calls deliveries reports |
	self assert: (self replenish: 10 token: 'r1') isCommitted.
	self fault: #(#journal #unavailable).
	responses := self sellAtOnce: #('c1' 'c2' 'c3' 'c4').
	self assert: (responses allSatisfy: [ :each | each isCommitted ]).
	ids := responses inject: #() into: [ :all :each | all , (self effectIdsOf: each) ].
	self assert: ids asSet size equals: 4.
	self fault: #(#journal #available).
	self runFor: 12000.
	self assertOneOrderEach: ids.
	calls := (self ask: #log) select: [ :each | (each at: 2) = #dispatch and: [ each last first ~= #unavailable ] ].
	deliveries := (calls select: [ :each | (each at: 5) = #deliver: ]) collect: [ :each | each first ].
	reports := (calls select: [ :each | (each at: 5) = #report:attempt:outcome:evidence: ]) collect: [ :each | each first ].
	self assert: deliveries size equals: 4.
	self assert: (deliveries inject: 0 into: [ :latest :each | latest max: each ]) < (reports inject: reports first into: [ :earliest :each | earliest min: each ]) description: 'the four deliveries were on their way together'
]

{ #category : #tests }
TesseraEffectGateTest >> testADeposedLeadersPacketArrivesAfterItsSuccessors [
	"L2656 and §6.4.2 L1638, one effect dispatched by two leaders at once: the leader's delivery is held on its way for 3 seconds, and the leader crashes before its answer. The new leader, which does not know whether the earlier attempt arrived, reports it unknown; the journal authorizes another under the same effect ID for an idempotent recipient, and the new leader's delivery creates the order. The deposed leader's packet then arrives and is recognized (#exists): one order."
	| sale ids old answers |
	self assert: (self replenish: 5 token: 'r1') isCommitted.
	self fault: #(#journal #unavailable).
	sale := self sell: 's1'.
	ids := self effectIdsOf: sale.
	self fault: #(#recipient #holdNext 3000).
	self fault: #(#journal #available).
	old := self leader.
	self runUntil: #journal answered: #authorize:.
	self runFor: 100.
	self fault: { #crash. old } asReadOnlyCopy.
	self runFor: 6000.
	self fault: { #restart. old } asReadOnlyCopy.
	self runFor: 6000.
	self assertOneOrderEach: ids.
	answers := ((self ask: #log) select: [ :each | (each at: 2) = #dispatch and: [ (each at: 4) = #recipient ] ]) collect: [ :each | each last first ].
	self assert: answers asArray equals: #(#created #exists)
]

{ #category : #tests }
TesseraEffectGateTest >> testAnotherBindingOrEffectSetForAJournaledKeyIsQuarantined [
	"L2658 and §6.4.1 L1598: once a key's association is registered, an attempt to register it with another binding, and one with another effect set, is quarantined and authorizes nothing; the key's item goes on under its first registration, dispatched to one order with its own instruction. At the home, the same key with another binding is RequestIdConflict."
	| sale ids replacements conflict |
	self assert: (self replenish: 5 token: 'r1') isCommitted.
	self fault: #(#journal #unavailable).
	sale := self sell: 's1'.
	ids := self effectIdsOf: sale.
	self fault: #(#journal #available).
	self runUntil: #journal answered: #register:.
	self fault: { #journal. #replace. ids first. #binding } asReadOnlyCopy.
	self fault: { #journal. #replace. ids first. #effects } asReadOnlyCopy.
	self runFor: 1.
	replacements := ((self ask: #log) select: [ :each | (each at: 2) = #replacement ]) collect: [ :each | each last first ].
	self assert: replacements asArray equals: #(#quarantined #quarantined).
	self runFor: 12000.
	self assertOneOrderEach: ids.
	self assert: ((self ordersOf: ids first) first at: 2) equals: (TesseraTce encode: (TesseraValues structureOf: (TesseraShipOrder for: 's1'))).
	conflict := self submit: (self attempt: #sellOneFor: with: #('other') token: 's1' session: alice attempt: 1) at: self leader.
	self assert: conflict kind equals: #requestIdConflict
]

{ #category : #helpers }
TesseraEffectGateTest >> sellAtOnce: someTokens [
	"Alice's sales under someTokens, delivered to the leader in one instant, then 3 seconds run: their responses, in order."
	| replies |
	replies := someTokens collect: [ :each | SharedQueue new: 4 ].
	someTokens doWithIndex: [ :token :i |
		(world request: #invoke:operation:node:home:at:replyTo: withArguments: { Tessera attemptOn: target requestId: (alice requestId: token) send: #sellOneFor: withArguments: { token } attempt: 1. #submit:. self leader. configuration home. self now. (replies at: i) reference } asReadOnlyCopy) observation value ].
	self runFor: 3000.
	^ replies collect: [ :each | each next ]
]

{ #category : #running }
TesseraEffectGateTest >> outrunsTheHistoryFormat [
	"The deposed leader's late packet: the format notes a recipient call when the recipient handles it, with no attempt and no time of sending, so the packet sent under attempt 1 and handled after attempt 2 was reported reads as a dispatch outside the latest authorization, which the checker rejects (§6.4.2 L1638 allows it: 'A worker lease expiring does not prove its earlier packet cannot arrive'). Its history waits for the format to carry the attempt a call was sent under."
	^ self selector = #testADeposedLeadersPacketArrivesAfterItsSuccessors
]
