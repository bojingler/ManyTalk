"The outbox lifecycle at the home on a simulated group of three, with the test journal and an idempotent test recipient of NonProduction mode (TESSERA §6.4.1 L1602–L1634, §6.4.2, §6.4.5; §7.3's drain test L2499–L2506; TM6's slice 6h; the ground is TesseraDispatchCase's). A sale enqueues a shipment, an outbox item; its leader registers the key's complete association, has each attempt authorized, dispatches it under its effect ID, reports its outcome, and compacts it once the journal acknowledges its resolution, each step an OutboxControl entry. The drain test runs items 1 to 4 with the journal made unavailable alone, every voter domain present (L2497): only the dispatch stops, and no committed result changes. A lost reply of the recipient is resolved by another attempt under the same effect ID, and a new leader reports an attempt it did not make as of unknown outcome, one it found recorded and one it found authorized and never made (crash point #afterDispatching). The recipient without idempotency is TesseraUnresolvedDeliveryTest's."
Class {
	#name : #TesseraDispatchTest,
	#superclass : #TesseraDispatchCase,
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #tests }
TesseraDispatchTest >> testItemsAreRegisteredDispatchedResolvedAndCompacted [
	"§6.4.1 L1611, L1615, L1624: each sale's item is registered with the journal, dispatched under its effect ID once its attempt is authorized, resolved and compacted, each step an OutboxControl entry; the recipient holds one order for each, with the order [home, revision, ordinal] (L1634); every replica's outbox ends empty."
	| first second ids controls |
	self assert: (self replenish: 5 token: 'r1') isCommitted.
	first := self sell: 's1'.
	second := self sell: 's2'.
	self assert: first isCommitted.
	self assert: second isCommitted.
	ids := (self effectIdsOf: first) , (self effectIdsOf: second).
	self assert: ids size equals: 2.
	self runFor: 3000.
	(1 to: 3) do: [ :node | self assert: (self statesAt: node) isEmpty description: 'every item compacted at every replica' ].
	ids do: [ :each |
		self assert: (self journalRecordOf: each) first equals: #acknowledged.
		self assert: (self ordersOf: each) size equals: 1 ].
	controls := self outboxControls.
	self assert: (controls collect: [ :each | each first at: 2 ]) asArray equals: #(1 2 3 5 1 2 3 5) asArray.
	self assert: self digests asSet size equals: 1
]

{ #category : #tests }
TesseraDispatchTest >> testTheDrainTest [
	"§7.3 L2499–L2506: with the journal unavailable, sales are admitted until the outbox quota is reached; (1) each item is charged at its full self-contained size; (2) the next is NotAdmitted(OutboxBacklogExceeded) after its evaluation and nothing is recorded against its key; (3) a mutation without effects, one whose condition for an effect is false, a strict read, a retry lookup and a control transition (a session's close) go on; (4) once the journal recovers every item is registered, dispatched, resolved and compacted, and the refused key commits. The journal unavailable alone, every voter domain present (L2497): only the dispatch stops, and no committed result changes — each sale's lookup answers its receipt after the recovery as before."
	| var count var refused committed items backlog carol |
	self fault: #(#journal #unavailable).
	self assert: (self replenish: 20 token: 'r0') isCommitted.
	committed := OrderedCollection new.
	count := 0.
	refused := nil.
	[ refused isNil and: [ count < 20 ] ] whileTrue: [ | token response |
		count := count + 1.
		token := 's' , count printString.
		response := self sell: token.
		response isCommitted
			ifTrue: [ committed add: response ]
			ifFalse: [ refused := { token. response } ] ].
	self assert: refused notNil description: 'the quota was reached'.
	self assert: committed size >= 2.
	items := self outboxAt: self leader.
	self assert: items size equals: committed size.
	self assert: (items allSatisfy: [ :each | (each at: 2) = #pending ]) description: 'nothing registered while the journal is unavailable'.
	backlog := ((self homeOf: self leader) request: #outboxBacklog) observation value.
	self assert: backlog equals: (items inject: 0 into: [ :sum :each | sum + (each at: 3) size ]).
	self assert: backlog <= 1000.
	self assert: refused last kind equals: #notAdmitted.
	self assert: refused last text equals: #OutboxBacklogExceeded.
	self assert: (self lookUpSale: refused first) kind equals: #unrecorded.
	self assert: (self replenish: 1 token: 'r1') isCommitted.
	self assert: (self submit: (self attempt: #replenish:reorderingBelow: with: #(1 0) token: 'r2' session: alice attempt: 1) at: self leader) isCommitted.
	self assert: (self queryAt: self leader selector: #count with: #()) result equals: 22 - committed size.
	self assert: (self lookUpSale: 's1') receipt equals: committed first receipt.
	carol := TesseraSession issuedBy: authority to: 'carol' utf8Encoded.
	self assert: (self submit: (self attempt: #replenish: with: #(0) token: 'c1' session: carol attempt: 1) at: self leader) isCommitted.
	self assert: (self close: carol closeRequest at: self leader) kind equals: #closed.
	self fault: #(#journal #available).
	self runFor: 12000.
	(1 to: 3) do: [ :node | self assert: (self statesAt: node) isEmpty description: 'every item compacted at every replica' ].
	committed doWithIndex: [ :each :i |
		self assert: (self ordersOf: (self effectIdsOf: each) first) size equals: 1.
		self assert: (self lookUpSale: 's' , i printString) receipt equals: each receipt ].
	self assert: (self sell: refused first) isCommitted.
	self assert: self digests asSet size equals: 1
]

{ #category : #tests }
TesseraDispatchTest >> testALostReplyIsResolvedUnderTheSameEffectId [
	"§6.4.2 L1638–L1641: the recipient creates the order and its reply is lost; the leader reports the outcome unknown, the journal allows another attempt under the same effect ID, the recipient recognizes the order, and the item is resolved and compacted: one order, two attempts, the item dispatching twice."
	| sale id record |
	self fault: #(#recipient #loseReply).
	self assert: (self replenish: 2 token: 'r1') isCommitted.
	sale := self sell: 's1'.
	self assert: sale isCommitted.
	id := (self effectIdsOf: sale) first.
	self runFor: 3000.
	(1 to: 3) do: [ :node | self assert: (self statesAt: node) isEmpty ].
	self assert: (self ordersOf: id) size equals: 1.
	record := self journalRecordOf: id.
	self assert: record first equals: #acknowledged.
	self assert: (record at: 2) equals: 2.
	self assert: (record last first) equals: #exists.
	self assert: (self outboxControls collect: [ :each | each first at: 2 ]) asArray equals: #(1 2 2 3 5) asArray.
	self assert: self digests asSet size equals: 1
]

{ #category : #tests }
TesseraDispatchTest >> testANewLeaderReportsAnAttemptItDidNotMakeAsUnknown [
	"§6.4.2 L1646 and the design's 6h: the recipient unavailable, the leader's attempts fail and the item stays dispatching; its voter crashes, and the new leader, knowing nothing of an earlier term's attempt, reports its outcome unknown, has another authorized under the same effect ID once the recipient is back, and resolves and compacts the item: one order, at every replica, the crashed voter's too once it is back."
	| sale id old record |
	self fault: #(#recipient #unavailable).
	self assert: (self replenish: 2 token: 'r1') isCommitted.
	sale := self sell: 's1'.
	self assert: sale isCommitted.
	id := (self effectIdsOf: sale) first.
	self runFor: 500.
	self assert: ((self statesAt: self leader) collect: [ :each | each at: 2 ]) asArray equals: #(#dispatching) asArray.
	old := self leader.
	self fault: { #crash. old } asReadOnlyCopy.
	self fault: #(#recipient #available).
	self runFor: 12000.
	self deny: self leader = old.
	self assert: (self statesAt: self leader) isEmpty.
	self fault: { #restart. old } asReadOnlyCopy.
	self runFor: 3000.
	(1 to: 3) do: [ :node | self assert: (self statesAt: node) isEmpty ].
	self assert: (self ordersOf: id) size equals: 1.
	record := self journalRecordOf: id.
	self assert: record first equals: #acknowledged.
	self assert: (record at: 2) >= 2.
	self assert: self digests asSet size equals: 1
]

{ #category : #tests }
TesseraDispatchTest >> testANewLeaderTakesUpAnAttemptAuthorizedAndNeverMade [
	"The leader crashes after it commits Dispatching 1 and before it dispatches (crash point #afterDispatching): the attempt is authorized and recorded, and never made. The new leader reports its outcome unknown; the idempotent recipient's journal allows another attempt under the same effect ID, which creates the one order (§6.4.2 L1638)."
	| sale id old record |
	old := self leader.
	self arm: #afterDispatching at: old.
	self assert: (self replenish: 2 token: 'r1') isCommitted.
	sale := self sell: 's1'.
	self assert: sale isCommitted.
	id := (self effectIdsOf: sale) first.
	self runFor: 12000.
	self deny: (self isUp: old).
	self assert: (self statesAt: self leader) isEmpty.
	self fault: { #restart. old } asReadOnlyCopy.
	self runFor: 3000.
	(1 to: 3) do: [ :node | self assert: (self statesAt: node) isEmpty ].
	self assert: (self ordersOf: id) size equals: 1.
	record := self journalRecordOf: id.
	self assert: record first equals: #acknowledged.
	self assert: (record at: 2) equals: 2.
	self assert: record last first equals: #created.
	self assert: self codesOfControls equals: #(1 2 2 3 5) asArray.
	self assert: self digests asSet size equals: 1
]
