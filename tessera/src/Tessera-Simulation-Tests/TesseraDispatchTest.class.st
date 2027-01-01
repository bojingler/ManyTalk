"The outbox lifecycle at the home on a simulated group of three, with the test journal and an idempotent test recipient of NonProduction mode (TESSERA §6.4.1 L1605–L1637, §6.4.2, §6.4.5; §7.3's drain test L2503–L2510; TM6's slice 6h; the ground is TesseraDispatchCase's). A sale enqueues a shipment, an outbox item; its leader registers the key's complete association, has each attempt authorized, dispatches it under its effect ID, reports its outcome, and compacts it once the journal acknowledges its resolution, each step an OutboxControl entry. The drain test runs items 1 to 4 with the journal made unavailable alone, every voter domain present (L2501): only the dispatch stops, and no committed result changes. A lost reply of the recipient is resolved by another attempt under the same effect ID, and a new leader reports an attempt it did not make as of unknown outcome, one it found recorded and one it found authorized and never made (crash point #afterDispatching). The recipient without idempotency is TesseraUnresolvedDeliveryTest's."
Class {
	#name : #TesseraDispatchTest,
	#superclass : #TesseraDispatchCase,
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #tests }
TesseraDispatchTest >> testItemsAreRegisteredDispatchedResolvedAndCompacted [
	"§6.4.1 L1614, L1618, L1627: each sale's item is registered with the journal, dispatched under its effect ID once its attempt is authorized, resolved and compacted, each step an OutboxControl entry; the recipient holds one order for each, with the order [home, revision, ordinal] (L1637); every replica's outbox ends empty."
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
	"§7.3 L2503–L2510: with the journal unavailable, sales are admitted until the outbox quota is reached; (1) each item is charged at its full self-contained size; (2) the next is NotAdmitted(OutboxBacklogExceeded) after its evaluation and nothing is recorded against its key; (3) a mutation without effects, one whose condition for an effect is false, a strict read, a retry lookup and a control transition (a session's close) go on; (4) once the journal recovers every item is registered, dispatched, resolved and compacted, and the refused key commits. The journal unavailable alone, every voter domain present (L2501): only the dispatch stops, and no committed result changes — each sale's lookup answers its receipt after the recovery as before."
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
	"§6.4.2 L1641–L1644: the recipient creates the order and its reply is lost; the leader reports the outcome unknown, the journal allows another attempt under the same effect ID, the recipient recognizes the order, and the item is resolved and compacted: one order, two attempts, the item dispatching twice."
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
	"§6.4.2 L1649 and the design's 6h: the recipient unavailable, the leader's attempts fail and the item stays dispatching; its voter crashes, and the new leader, knowing nothing of an earlier term's attempt, reports its outcome unknown, has another authorized under the same effect ID once the recipient is back, and resolves and compacts the item: one order, at every replica, the crashed voter's too once it is back."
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
	"The leader crashes after it commits Dispatching 1 and before it dispatches (crash point #afterDispatching): the attempt is authorized and recorded, and never made. The new leader reports its outcome unknown; the idempotent recipient's journal allows another attempt under the same effect ID, which creates the one order (§6.4.2 L1641)."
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

{ #category : #helpers }
TesseraDispatchTest >> ordersAfterCrashing: someNodes checkpoint: aBoolean [
	"Two sales are committed while the journal is unavailable, after a checkpoint that every voter keeps where aBoolean is true; then someNodes stop, the journal is available again, they start again, and thirty seconds pass in which no caller says anything: { how many orders the recipient has of each of the two. the revision and the size of the outbox of each replica of the home }."
	| sales ids |
	self fault: #(#journal #unavailable).
	self assert: (self replenish: 5 token: 'r0') isCommitted.
	aBoolean ifTrue: [
		self checkpointAt: self leader.
		self runFor: 3000 ].
	sales := (1 to: 2) collect: [ :i | self sell: 's' , i printString ].
	ids := (sales collect: [ :each | (self effectIdsOf: each) first ]) asArray.
	someNodes do: [ :each | self fault: { #crash. each } asReadOnlyCopy ].
	self runFor: 500.
	self fault: #(#journal #available).
	someNodes do: [ :each | self fault: { #restart. each } asReadOnlyCopy ].
	self runFor: 30000.
	^ {
		(ids collect: [ :each | (self ordersOf: each) size ]) asArray.
		(#(1 2 3) collect: [ :each | { ((self homeOf: each) request: #revision) observation value. (self statesAt: each) size } ]) asArray }
]

{ #category : #tests }
TesseraDispatchTest >> testALeaderThatWentOnRunningDispatchesWhatItsPredecessorLeft [
	"The leader alone stops and starts again: the next one, which went on running, takes up the outbox at its election (TesseraHome led)."
	| found |
	found := self ordersAfterCrashing: { self leader } checkpoint: false.
	self assert: found first = #(1 1) asArray description: 'orders made, and { revision. outbox items } at each replica: ' , found printString
]

{ #category : #tests }
TesseraDispatchTest >> testAGroupThatStartedAgainDispatchesWhatItHolds [
	"All three stop and start again. The voters hold the sales in their logs and do not know them to be committed until one of them leads and commits an entry of its own term (§2.1), and no replica has applied them: the next leader makes itself ready for them at its election (TesseraHome holdsUndecidedWork)."
	| found |
	found := self ordersAfterCrashing: #(1 2 3) checkpoint: false.
	self assert: found first = #(1 1) asArray description: 'orders made, and { revision. outbox items } at each replica: ' , found printString
]

{ #category : #tests }
TesseraDispatchTest >> testAGroupThatStartedFromACheckpointDispatchesWhatCameAfterIt [
	"As testAGroupThatStartedAgainDispatchesWhatItHolds, each replica beginning with its voter's copy, in which nothing waits, and the sales committed after it."
	| found |
	found := self ordersAfterCrashing: #(1 2 3) checkpoint: true.
	self assert: ((self ask: #log) count: [ :each | each includes: #restored ]) = 3 description: 'each replica began with its copy'.
	self assert: found first = #(1 1) asArray description: 'orders made, and { revision. outbox items } at each replica: ' , found printString
]

{ #category : #tests }
TesseraDispatchTest >> testALeaderDispatchesWhatItsPredecessorAnsweredLast [
	"The leader answers a sale and stops before its next heartbeat, with which the others would hear that the sale is committed. Its successor went on running, has the sale in its log and has not applied it: it makes itself ready for it at its election (TesseraHome holdsUndecidedWork). The caller has its answer and asks nothing more."
	| replies var ticks sale |
	self fault: #(#journal #unavailable).
	self assert: (self replenish: 5 token: 'r0') isCommitted.
	replies := self deliver: (self attempt: #sellOneFor: with: #('s1') token: 's1' session: alice attempt: 1) operation: #submit: at: self leader after: 0.
	ticks := 0.
	[ replies isEmpty and: [ ticks < 1000 ] ] whileTrue: [
		self runFor: 1.
		ticks := ticks + 1 ].
	self fault: { #crash. self leader } asReadOnlyCopy.
	sale := self responseOn: replies.
	self assert: sale isCommitted.
	self fault: #(#journal #available).
	self runFor: 30000.
	self assert: (self ordersOf: (self effectIdsOf: sale) first) size equals: 1.
	self assert: self digests asSet size equals: 1
]

{ #category : #tests }
TesseraDispatchTest >> testAnAttemptThatWaitsForTheLeaseIsFound [
	"The journal authorized an attempt, and its Dispatching entry waits for the lease of its leader's voter: the attempt is held unsent, and the operator has to hear of it (TesseraWorld proposesDispatchingOf:; §6.4.2 L1649)."
	| effect leader |
	self assert: (self replenish: 5 token: 'r') isCommitted.
	leader := self leader.
	self deliver: (self attempt: #sellOneFor: with: #('a') token: 'a' session: alice attempt: 1) operation: #submit: at: leader after: 1.
	self runUntil: #journal answered: #authorize:.
	effect := (self statesAt: leader) first first.
	self assert: ((self statesAt: leader) first at: 2) equals: #registered.
	self fault: #(#authority #stop).
	self fault: #(#endLeases).
	self runFor: 40.
	self assert: self codesOfControls equals: #(1) asArray.
	self assert: ((world request: #proposesDispatchingOf: with: effect) observation value)
]
