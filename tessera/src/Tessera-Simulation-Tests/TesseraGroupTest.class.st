"TESSERA §1.2's example on a simulated group of three voters (TesseraGroupCase; TesseraWorld; the TESSERA session's TM2 design): the home opens on the leader and every replica applies what commits; a request commits once through the group and its retry answers its receipt; the decisive Phase 0 test of §8 — reserve the last item, lose the reply, crash during application, replace the leader, retry: the caller obtains the recorded outcome without a second reservation or shipment instruction, the crashed replica recovers by replay to the others' state, and the next buyer is sold out; and §7.2's failure from a deposed leader: strict queries a cut-off leader evaluates are answered Unavailable, never with a failure or result it could not log. exportHistories writes these runs, and TesseraGroupRecoveryTest's, as the checker's histories."
Class {
	#name : #TesseraGroupTest,
	#superclass : #TesseraGroupCase,
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #helpers }
TesseraGroupTest >> countAt: aNode [
	"The stock's count by a strict query through the group."
	^ (self request: (TesseraTce encode: (TesseraRecords queryReceiver: (TesseraQualifiedReference timeline: 1 oid: root oid) operation: (TesseraRecords sendOperation: #count) arguments: #() declared: #())) operation: #query: at: aNode) result
]

{ #category : #tests }
TesseraGroupTest >> testARequestCommitsOnceThroughTheGroup [
	| leader first again |
	leader := self leader.
	first := self submit: (self attempt: #replenish: with: #(3) token: 'deploy' session: alice attempt: 1) at: leader.
	self assert: first isCommitted.
	self assert: first result equals: 3.
	again := self submit: (self attempt: #replenish: with: #(3) token: 'deploy' session: alice attempt: 2) at: leader.
	self assert: again receipt = first receipt description: 'one key, one transition, one receipt (§1.4)'.
	self assert: (self countAt: leader) equals: 3.
	self runFor: 1000.
	self assert: self digests asSet size = 1 description: 'the replicas applied the same prefix (§2.2)'
]

{ #category : #tests }
TesseraGroupTest >> testTheDecisiveTest [
	"TESSERA §8's decisive Phase 0 test: reserve the last item, lose the reply, crash during application — after the stock's decrement is installed, before the receipt and the outbox are (§2.2's crash case) —, replace the leader, and retry. The caller obtains the recorded outcome, without a second reservation or shipment instruction; the crashed replica recovers by replay to the others' state; the next buyer is sold out."
	| first lost second retry sold |
	first := self leader.
	self assert: (self submit: (self attempt: #replenish: with: #(1) token: 'deploy' session: alice attempt: 1) at: first) result equals: 1.
	(world request: #arm:node:at: withArguments: { #afterInstall. first. self now } asReadOnlyCopy) observation value.
	lost := self submit: (self attempt: #sellOneFor: with: #('order-a') token: 'order-a' session: alice attempt: 1) at: first.
	self assert: lost isNil description: 'no reply: the leader crashed while it applied the sale'.
	self deny: ((self ask: #roles) anySatisfy: [ :each | each first = first ]).
	second := self leader.
	self deny: second = first.
	retry := self submit: (self attempt: #sellOneFor: with: #('order-a') token: 'order-a' session: alice attempt: 2) at: second.
	self assert: retry isCommitted.
	self assert: retry result = 0 description: 'the recorded outcome: the last item reserved once'.
	self assert: (self outboxAt: second) size = 1 description: 'one shipment instruction'.
	sold := self submit: (self attempt: #sellOneFor: with: #('order-b') token: 'order-b' session: bob attempt: 1) at: second.
	self assert: sold isRejected.
	self assert: sold detail equals: #(#signal #TesseraSoldOut 'sold out').
	(world request: #fault:at: withArguments: { { #restart. first } asReadOnlyCopy. self now } asReadOnlyCopy) observation value.
	self runFor: 3000.
	self assert: (self ask: #roles) size equals: 3.
	self assert: self digests asSet size = 1 description: 'the crashed replica, replayed, holds the whole sale: one decrement, its receipt, one instruction (§2.2)'.
	self assert: (self outboxAt: first) size equals: 1
]

{ #category : #tests }
TesseraGroupTest >> testTheHomeOpensOnTheLeaderAndEveryReplicaAppliesIt [
	self assert: root class equals: TesseraQualifiedReference.
	self runFor: 1000.
	self assert: (self ask: #roles) size equals: 3.
	self assert: self digests asSet size = 1 description: 'every replica applied the block and the root, and nothing else'
]

{ #category : #histories }
TesseraGroupTest class >> exportHistories [
	"Run each scenario of the operation specification stock-1 on the group — my tests, and TesseraGroupRecoveryTest's crash and corruption cases — and write its history to the Transcript, framed by a line '>>> tessera-history <name>' and a line '<<< tessera-history', for the checker written apart (T27; tessera/tools/export_histories.py splits them into files). A test that runs several scenarios leaves the last one's history. Answers how many were written. Opt-in: no test calls it."
	| scenarios |
	scenarios := {
		{ self. #testTheDecisiveTest }.
		{ self. #testARequestCommitsOnceThroughTheGroup }.
		{ self. #testTheHomeOpensOnTheLeaderAndEveryReplicaAppliesIt }.
		{ self. #testAFailureFromADeposedLeaderIsUnavailable }.
		{ TesseraGroupRecoveryTest. #testACrashAtEachPointOfAnEntryLeavesAllOfItOrNone }.
		{ TesseraGroupRecoveryTest. #testACorruptedEntryStopsItsVoterUntilItIsRebuiltFromItsPeers } }.
	scenarios do: [ :each | | test |
		test := each first selector: each last.
		test setUp.
		test perform: each last.
		Transcript show: '>>> tessera-history ' , each last asString; cr.
		test historyLines do: [ :line | Transcript show: line; cr ].
		Transcript show: '<<< tessera-history'; cr ].
	^ scenarios size
]

{ #category : #tests }
TesseraGroupTest >> testAFailureFromADeposedLeaderIsUnavailable [
	"§7.2, 'A failure from a deposed leader' (§2.3, 'A failure is ordered as a result is'; §1.4): the leader is cut off from the other voters, its callers' channels open, while a new leader commits a turn. The strict queries the old leader evaluates — one that fails (the stock is sold out), one that would store, one that reads — cannot commit their NoOp or observation, so it answers none of them with the failure, MutationRequiresRequest or the result it found, nor OutcomeUnknown, which stands for a mutating request: each is Unavailable or a redirect, or is not answered. The group logs nothing of them."
	| first others failing storing reading second answers |
	first := self leader.
	others := (#(1 2 3) reject: [ :each | each = first ]) asArray asReadOnlyCopy.
	self fault: { #partition. { { first } asReadOnlyCopy. others } asReadOnlyCopy } asReadOnlyCopy.
	failing := self deliver: (self queryOf: #reserveOneOrFail with: #()) operation: #query: at: first after: 0.
	storing := self deliver: (self queryOf: #replenish: with: #(1)) operation: #query: at: first after: 10.
	reading := self deliver: (self queryOf: #count with: #()) operation: #query: at: first after: 20.
	self runFor: 2000.
	second := ((self ask: #leaders) detect: [ :each | others includes: each first ]) first.
	self assert: (self submit: (self attempt: #replenish: with: #(2) token: 'restock' session: alice attempt: 1) at: second) isCommitted.
	self fault: { #heal } asReadOnlyCopy.
	self runFor: 3000.
	answers := { failing. storing. reading } collect: [ :each | self responseOn: each ].
	self assert: (answers allSatisfy: [ :each | each isNil or: [ #(#unavailable #redirect) includes: each kind ] ]) description: 'no failure, result or OutcomeUnknown from a leader that commits nothing'.
	self assert: (answers anySatisfy: [ :each | each notNil and: [ each kind = #unavailable ] ]) description: 'the query whose NoOp could not commit is answered Unavailable'.
	self assert: (self countOf: #noOp) equals: 0.
	self assert: (self countOf: #strictObservation) equals: 0
]

{ #category : #helpers }
TesseraGroupTest >> queryOf: aSelector with: someArguments [
	"The canonical bytes of a strict query of the root."
	^ TesseraTce encode: (TesseraRecords queryReceiver: (TesseraQualifiedReference timeline: 1 oid: root oid) operation: (TesseraRecords sendOperation: aSelector) arguments: someArguments declared: #())
]

{ #category : #histories }
TesseraGroupTest class >> printEveryCase [
	"Write to the Transcript a line 'case <class> <selector>' for every test of every simulated group case (TesseraGroupCase's subclasses), for tessera/tools/export_histories.py --every, which runs each in a process of its own (exportHistoryOf:selector:): a case leaves its world's actors behind, which a process of its own ends, as the test runner's does. A case that runs a broken variant on purpose (isCounterexample: a ledger §7.3 must catch) is left out: its history is a counterexample, which the checker is to reject, not one of the run's (TM6's slice 6d2b). So is a case whose run holds what the format cannot yet express (outrunsTheHistoryFormat; TM6's slice 6j). Answers how many."
	| var count |
	count := 0.
	TesseraGroupCase allSubclasses asArray do: [ :class |
		((class selectors asArray select: [ :each | each beginsWith: 'test' ]) reject: [ :each | | case |
			case := class selector: each.
			case isCounterexample or: [ case outrunsTheHistoryFormat ] ]) do: [ :selector |
			Transcript show: 'case ' , class name asString , ' ' , selector asString; cr.
			count := count + 1 ] ].
	^ count
]

{ #category : #histories }
TesseraGroupTest class >> exportHistoryOf: aClassName selector: aSelector [
	"Run the simulated group case aClassName >> aSelector and write its run's history, in the format's current version, to the Transcript framed as exportHistories frames it, named <class>-<selector>; a case that fails still writes what it ran, its name ending in -failed. For the checker written apart (T27; tessera/tools/export_histories.py --every), so that every simulated run's history is judged, not the six scenarios alone. Opt-in: no test calls it."
	| test var name |
	test := (Smalltalk at: aClassName asSymbol) selector: aSelector asSymbol.
	name := aClassName asString , '-' , aSelector asString.
	test setUp.
	[ [ test perform: aSelector asSymbol ] on: Error , TestFailure do: [ :e | name := name , '-failed' ].
	  Transcript show: '>>> tessera-history ' , name; cr.
	  test historyLines do: [ :line | Transcript show: line; cr ].
	  Transcript show: '<<< tessera-history'; cr ] ensure: [ test tearDown ].
	^ name
]
