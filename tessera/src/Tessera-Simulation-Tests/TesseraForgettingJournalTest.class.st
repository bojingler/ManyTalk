"A journal that does not know an item its home holds Registered or later (TESSERA §6.4.1 L1628, L1624; §6.3; TM6's slice 6m; the ground is TesseraDispatchCase's, its recipient idempotent): the journal has failed its assumption — it keeps what it registered and recorded —, and the test makes it fail so with TesseraTestJournal forget:. The home never registers the item again, since an attempt may have been authorized and dispatched under the registration that was lost; an item not yet Resolved goes to UnresolvedDelivery under its last attempt — from Registered directly, attempt 0 —, which only reconciliation leaves, and the test journal reconciles nothing it does not know (the port's profile says so). Its other keys go on: the item holds back nothing but itself."
Class {
	#name : #TesseraForgettingJournalTest,
	#superclass : #TesseraDispatchCase,
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #helpers }
TesseraForgettingJournalTest >> registerCallsAfterForgetOf: anEffectId [
	"The journal events of the history after the test's forget of anEffectId that register an association naming it: none, from a correct home (L1628: it MUST NOT register the item again on its own)."
	| lines hex at |
	lines := self historyLines.
	hex := TesseraTce hexOf: anEffectId.
	at := (1 to: lines size) detect: [ :i | ((lines at: i) includesSubstring: '"op":"forget"') and: [ (lines at: i) includesSubstring: hex ] ] ifNone: [ ^ nil ].
	^ ((lines copyFrom: at + 1 to: lines size) select: [ :each | (each includesSubstring: '"op":"register"') and: [ each includesSubstring: hex ] ]) asArray
]

{ #category : #helpers }
TesseraForgettingJournalTest >> stateEverywhere [
	"The state of the first outbox item at each replica, or nil where there is none."
	^ ((1 to: 3) collect: [ :node | (self statesAt: node) ifEmpty: [ nil ] ifNotEmpty: [ :states | states first at: 2 ] ]) asArray
]

{ #category : #tests }
TesseraForgettingJournalTest >> testADispatchingItemTheJournalForgotIsUnresolvedUnderItsAttempt [
	"§6.4.1 L1628: the recipient unavailable, the item is Dispatching under some attempt n when the journal forgets it; the leader's next call finds no effect, its lookup no record, and the item goes to UnresolvedDelivery under n, the attempt of its last Dispatching change. With the recipient available again nothing more is attempted: no order is made, and no registration is sent again."
	| sale id changes lastDispatching |
	self fault: #(#recipient #unavailable).
	self assert: (self replenish: 2 token: 'r1') isCommitted.
	sale := self sell: 's1'.
	self assert: sale isCommitted.
	id := (self effectIdsOf: sale) first.
	self runFor: 3000.
	self assert: ((self statesAt: self leader) first at: 2) equals: #dispatching.
	self forget: id.
	self runFor: 8000.
	self assert: (self journalRecordOf: id) first equals: #unknown.
	self assert: self stateEverywhere equals: #(#unresolvedDelivery #unresolvedDelivery #unresolvedDelivery) asArray.
	changes := self outboxControls inject: OrderedCollection new into: [ :all :each | all addAll: each; yourself ].
	lastDispatching := (changes select: [ :each | (each at: 2) = 2 ]) last at: 3.
	self assert: lastDispatching >= 1.
	self assert: (changes last at: 2) equals: 4.
	self assert: (changes last at: 3) equals: lastDispatching.
	self assert: ((self statesAt: self leader) first at: 3) equals: lastDispatching.
	self assert: self codesOfControls first equals: 1.
	self fault: #(#recipient #available).
	self runFor: 8000.
	self assert: self stateEverywhere equals: #(#unresolvedDelivery #unresolvedDelivery #unresolvedDelivery) asArray.
	self assert: (self ordersOf: id) isEmpty.
	self assert: (self journalRecordOf: id) first equals: #unknown.
	self assert: (self registerCallsAfterForgetOf: id) isEmpty description: 'the home never registers the item again'.
	self assert: self digests asSet size equals: 1
]

{ #category : #tests }
TesseraForgettingJournalTest >> testARegisteredItemTheJournalForgotIsUnresolvedAndNeverRegisteredAgain [
	"§6.4.1 L1628, L1624: the journal registers the sale's association and forgets it before the leader's authorization reaches it. The authorization finds no effect, the leader's lookup finds no record, and the item, Registered at the home, goes to UnresolvedDelivery under attempt 0 — from Registered directly —, with no attempt and no second registration. The journal cannot reconcile what it does not know, so the item stays; a later sale of another key is dispatched and compacted beside it."
	| sale id var steps later laterId |
	self fault: #(#journal #unavailable).
	self assert: (self replenish: 3 token: 'r1') isCommitted.
	sale := self sell: 's1'.
	self assert: sale isCommitted.
	id := (self effectIdsOf: sale) first.
	self fault: #(#journal #available).
	steps := 0.
	[ (self journalRecordOf: id) first = #registered or: [ steps >= 5000 ] ] whileFalse: [
		self runFor: 1.
		steps := steps + 1 ].
	self assert: (self journalRecordOf: id) first equals: #registered.
	self forget: id.
	self runFor: 12000.
	self assert: (self journalRecordOf: id) first equals: #unknown.
	self assert: self stateEverywhere equals: #(#unresolvedDelivery #unresolvedDelivery #unresolvedDelivery) asArray.
	self assert: ((self statesAt: self leader) first at: 3) equals: 0.
	self assert: self codesOfControls equals: #(1 4) asArray.
	self assert: (self ordersOf: id) isEmpty.
	self assert: (self registerCallsAfterForgetOf: id) isEmpty description: 'the home never registers the item again'.
	self reconcile: id as: #resolve.
	later := self sell: 's2'.
	self assert: later isCommitted.
	laterId := (self effectIdsOf: later) first.
	self runFor: 8000.
	self assert: (self journalRecordOf: id) first equals: #unknown.
	self assert: (self ordersOf: laterId) size equals: 1.
	self assert: (self journalRecordOf: laterId) first equals: #acknowledged.
	(1 to: 3) do: [ :node |
		self assert: ((self statesAt: node) collect: [ :each | each first ]) asArray equals: { id }.
		self assert: ((self statesAt: node) first at: 2) equals: #unresolvedDelivery ].
	self assert: self digests asSet size equals: 1
]

{ #category : #tests }
TesseraForgettingJournalTest >> testAForgottenItemIsNotDeniedAnOrderWhileItsCallIsOnItsWay [
	"§6.4.2 L1648 (v1.6's eighth draft): an item is UnresolvedDelivery at an idempotent recipient too, after the journal loses its registration, and a resolution stating that no order was made needs the finding there as well: 'idempotency prevents a second order, not the first'. The leader's call to the recipient is held on its way for 20 seconds, the journal forgets the item and the leader crashes; the new leader finds no record of it. The operator finds no order, but the call on its way, and does not resolve the item as not ordered. The call arrives and makes the one order. The journal reconciles nothing it does not know, so the item stays, and no attempt is made again."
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
	self forget: id.
	self fault: { #crash. old } asReadOnlyCopy.
	self runFor: 12000.
	self assert: ((self statesAt: self leader) collect: [ :each | each at: 2 ]) asArray equals: #(#unresolvedDelivery) asArray.
	self assert: (self journalRecordOf: id) first equals: #unknown.
	self assert: (self ordersOf: id) isEmpty.
	self reconcile: id as: #resolve.
	self runFor: 10.
	self assert: (self notResolvedOf: id) asArray equals: #(#callInFlight) asArray.
	self runFor: 10000.
	self assert: (self ordersOf: id) size equals: 1.
	self fault: { #restart. old } asReadOnlyCopy.
	self runFor: 8000.
	self assert: self stateEverywhere equals: #(#unresolvedDelivery #unresolvedDelivery #unresolvedDelivery) asArray.
	self assert: (self ordersOf: id) size equals: 1.
	self assert: (self registerCallsAfterForgetOf: id) isEmpty description: 'the home never registers the item again'.
	self assert: self digests asSet size equals: 1
]
