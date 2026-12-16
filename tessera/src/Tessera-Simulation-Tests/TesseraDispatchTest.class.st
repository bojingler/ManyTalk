"The outbox lifecycle at the home on a simulated group of three, with the test journal and recipient of NonProduction mode (TESSERA §6.4.1 L1593–L1619, §6.4.2, §6.4.5; §7.3's drain test L2479–L2486; TM6's slice 6h): the home dispatches (its configuration's dispatchMode #nonProduction) and the world keeps a journal and a recipient (useDispatch:seed:, the recipient's mode recipientMode, idempotent here). A sale enqueues a shipment, an outbox item; its leader registers the key's complete association, has each attempt authorized, dispatches it under its effect ID, reports its outcome, and compacts it once the journal acknowledges its resolution, each step an OutboxControl entry. The outbox quota is 1,000 bytes, a gate run's scaling of Appendix A's 32 MiB, which the run reports (withOutboxQuota:), so that a few sales fill it for the drain test. The cases read the replicas' outbox states (statesAt:), the journal's records and the recipient's orders through the world (journalRecordOf:, ordersOf:), the OutboxControl entries of the committed log (outboxControls), and the effect IDs from the receipts (effectIdsOf:). A lost reply of the recipient is resolved by another attempt under the same effect ID, and a new leader reports an attempt it did not make as of unknown outcome. The drain test's repeat with an UnresolvedDelivery (L2487) and the recipient without idempotency are TM6's slice 6h2."
Class {
	#name : #TesseraDispatchTest,
	#superclass : #TesseraGroupCase,
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #running }
TesseraDispatchTest >> configure: aConfiguration [
	"The home dispatches its outbox (§6.4.5), under an outbox quota of 1,000 bytes, which a few sales fill (§2.4 L1019; Appendix A's 32 MiB scaled, as a gate run may and must report)."
	^ (aConfiguration withDispatchMode: #nonProduction) withOutboxQuota: 1000
]

{ #category : #helpers }
TesseraDispatchTest >> effectIdsOf: aResponse [
	"The effect IDs a committed response's receipt names (RCPT's effects, [ordinal, effectId] each)."
	^ ((TesseraTce decode: aResponse receipt) last collect: [ :each | each last ]) asArray
]

{ #category : #helpers }
TesseraDispatchTest >> journalRecordOf: anEffectId [
	^ (world request: #journalRecordOf: with: anEffectId) observation value
]

{ #category : #helpers }
TesseraDispatchTest >> ordersOf: anEffectId [
	^ (world request: #ordersOf: with: anEffectId) observation value
]

{ #category : #helpers }
TesseraDispatchTest >> outboxControls [
	"The OutboxControl entries of the committed log, their changes decoded, in log order."
	^ ((self ask: #committedLog) select: [ :each | each type = #outboxControl ]) collect: [ :each | (TesseraTce decode: each payload) at: 3 ]
]

{ #category : #running }
TesseraDispatchTest >> recipientMode [
	"The test recipient's mode: idempotent, with createIfAbsent (§6.4.2 L1623)."
	^ #idempotent
]

{ #category : #helpers }
TesseraDispatchTest >> replenish: anInteger token: aToken [
	^ self submit: (self attempt: #replenish: with: { anInteger } token: aToken session: alice attempt: 1) at: self leader
]

{ #category : #helpers }
TesseraDispatchTest >> sell: aToken [
	^ self submit: (self attempt: #sellOneFor: with: { aToken } token: aToken session: alice attempt: 1) at: self leader
]

{ #category : #running }
TesseraDispatchTest >> setUp [
	super setUp.
	(world request: #useDispatch:seed: withArguments: { self recipientMode. self seed } asReadOnlyCopy) observation value
]

{ #category : #helpers }
TesseraDispatchTest >> statesAt: aNode [
	"The outbox items of aNode's replica, { effectId. state. attempt } each."
	^ ((self homeOf: aNode) request: #outboxStates) observation value
]

{ #category : #tests }
TesseraDispatchTest >> testItemsAreRegisteredDispatchedResolvedAndCompacted [
	"§6.4.1 L1602, L1606, L1615: each sale's item is registered with the journal, dispatched under its effect ID once its attempt is authorized, resolved and compacted, each step an OutboxControl entry; the recipient holds one order for each, with the order [home, revision, ordinal] (L1619); every replica's outbox ends empty."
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
	self assert: (controls collect: [ :each | each first at: 2 ]) asArray equals: #(1 2 3 5 1 2 3 5).
	self assert: self digests asSet size equals: 1
]

{ #category : #helpers }
TesseraDispatchTest >> lookUpSale: aToken [
	^ self lookUp: (self attempt: #sellOneFor: with: { aToken } token: aToken session: alice attempt: 1) at: self leader
]

{ #category : #tests }
TesseraDispatchTest >> testTheDrainTest [
	"§7.3 L2479–L2486: with the journal unavailable, sales are admitted until the outbox quota is reached; (1) each item is charged at its full self-contained size; (2) the next is NotAdmitted(OutboxBacklogExceeded) after its evaluation and nothing is recorded against its key; (3) a mutation without effects, one whose condition for an effect is false, a strict read, a retry lookup and a control transition (a session's close) go on; (4) once the journal recovers every item is registered, dispatched, resolved and compacted, and the refused key commits."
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
	committed do: [ :each | self assert: (self ordersOf: (self effectIdsOf: each) first) size equals: 1 ].
	self assert: (self sell: refused first) isCommitted.
	self assert: self digests asSet size equals: 1
]

{ #category : #tests }
TesseraDispatchTest >> testALostReplyIsResolvedUnderTheSameEffectId [
	"§6.4.2 L1623–L1626: the recipient creates the order and its reply is lost; the leader reports the outcome unknown, the journal allows another attempt under the same effect ID, the recipient recognizes the order, and the item is resolved and compacted: one order, two attempts, the item dispatching twice."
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
	self assert: (self outboxControls collect: [ :each | each first at: 2 ]) asArray equals: #(1 2 2 3 5).
	self assert: self digests asSet size equals: 1
]

{ #category : #tests }
TesseraDispatchTest >> testANewLeaderReportsAnAttemptItDidNotMakeAsUnknown [
	"§6.4.2 L1631 and the design's 6h: the recipient unavailable, the leader's attempts fail and the item stays dispatching; its voter crashes, and the new leader, knowing nothing of an earlier term's attempt, reports its outcome unknown, has another authorized under the same effect ID once the recipient is back, and resolves and compacts the item: one order, at every replica, the crashed voter's too once it is back."
	| sale id old record |
	self fault: #(#recipient #unavailable).
	self assert: (self replenish: 2 token: 'r1') isCommitted.
	sale := self sell: 's1'.
	self assert: sale isCommitted.
	id := (self effectIdsOf: sale) first.
	self runFor: 500.
	self assert: ((self statesAt: self leader) collect: [ :each | each at: 2 ]) asArray equals: #(#dispatching).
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
