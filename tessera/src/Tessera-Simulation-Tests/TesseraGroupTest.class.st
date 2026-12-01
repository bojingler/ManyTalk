"TESSERA §1.2's example on a simulated group of three voters (TesseraWorld; the TESSERA session's TM2 design): the home opens on the leader and every replica applies what commits; a request commits once through the group and its retry answers its receipt; and the decisive Phase 0 test of §8 — reserve the last item, lose the reply, crash during application, replace the leader, retry: the caller obtains the recorded outcome without a second reservation or shipment instruction, the crashed replica recovers by replay to the others' state, and the next buyer is sold out."
Class {
	#name : #TesseraGroupTest,
	#superclass : #TestCase,
	#instVars : [ 'authority', 'configuration', 'world', 'root', 'stock', 'alice', 'bob' ],
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #helpers }
TesseraGroupTest >> ask: aSelector [
	^ (world request: aSelector) observation value
]

{ #category : #helpers }
TesseraGroupTest >> attempt: aSelector with: someArguments token: aToken session: aSession attempt: anInteger [
	^ Tessera attemptOn: stock requestId: (aSession requestId: aToken) send: aSelector withArguments: someArguments attempt: anInteger
]

{ #category : #helpers }
TesseraGroupTest >> countAt: aNode [
	"The stock's count by a strict query through the group."
	^ (self request: (TesseraTce encode: (TesseraRecords queryReceiver: (TesseraQualifiedReference timeline: 1 oid: root oid) operation: (TesseraRecords sendOperation: #count) arguments: #() declared: #())) operation: #query: at: aNode) result
]

{ #category : #helpers }
TesseraGroupTest >> digests [
	"The state digest of every live replica (asked while no run is under way)."
	^ ((self ask: #roles) collect: [ :each | ((self homeOf: each first) request: #stateDigest) observation value ]) asArray
]

{ #category : #helpers }
TesseraGroupTest >> homeOf: aNode [
	^ (world request: #homeOf: withArguments: { aNode } asReadOnlyCopy) observation value
]

{ #category : #helpers }
TesseraGroupTest >> leader [
	"The one voter that leads; the test fails if there is none or more than one."
	| leaders |
	leaders := self ask: #leaders.
	self assert: leaders size equals: 1.
	^ leaders first first
]

{ #category : #helpers }
TesseraGroupTest >> now [
	^ self ask: #now
]

{ #category : #helpers }
TesseraGroupTest >> outboxAt: aNode [
	^ ((self homeOf: aNode) request: #outboxItems) observation value
]

{ #category : #helpers }
TesseraGroupTest >> request: aRequest operation: aSelector at: aNode [
	"Deliver aRequest to aNode now, run the world for a while, and answer the response the caller received, or nil when none reached it."
	| replies |
	replies := SharedQueue new: 4.
	(world request: #invoke:operation:node:at:replyTo: withArguments: { aRequest. aSelector. aNode. self now. replies reference } asReadOnlyCopy) observation value.
	self runFor: 3000.
	replies size = 0 ifTrue: [ ^ nil ].
	^ replies next
]

{ #category : #helpers }
TesseraGroupTest >> runFor: someTicks [
	| done |
	done := SharedQueue new: 1.
	world send: #runUntil:replyTo: withArguments: { self now + someTicks. done reference } asReadOnlyCopy.
	done next
]

{ #category : #running }
TesseraGroupTest >> setUp [
	| homeId opened |
	authority := (Actor spawn: TesseraAuthority with: (ActorSpec build: [ :spec | spec name: 'tessera authority'; arguments: 'tessera-group' utf8Encoded ])) reference.
	homeId := (authority request: #createHome) observation value.
	configuration := TesseraHomeConfiguration
		home: homeId
		timeline: 1
		group: 'group-sim' utf8Encoded
		root: #TesseraStock
		classes: #(#TesseraStock)
		serials: (authority request: #reserveOidsFor:incarnation: with: homeId with: 1) observation value
		effects: (authority request: #reserveEffectIdsFor:incarnation: with: homeId with: 1) observation value
		manifest: (TesseraSha384 digestOf: 'tessera-group' utf8Encoded)
		credential: (authority request: #credentialBytes) observation value
		floor: (authority request: #floorBytes) observation value.
	world := TesseraWorld spawnSeed: 11 voters: 3.
	(world request: #start) observation value.
	self runFor: 2000.
	opened := SharedQueue new: 4.
	world send: #openHome:replyTo: withArguments: { configuration. opened reference } asReadOnlyCopy.
	self runFor: 1000.
	root := opened next.
	stock := RemoteStandIn for: TesseraStock oid: root oid timeline: 1.
	alice := TesseraSession issuedBy: authority to: 'alice' utf8Encoded.
	bob := TesseraSession issuedBy: authority to: 'bob' utf8Encoded
]

{ #category : #helpers }
TesseraGroupTest >> submit: anAttempt at: aNode [
	^ self request: anAttempt operation: #submit: at: aNode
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

{ #category : #helpers }
TesseraGroupTest >> historyLines [
	"The run so far, as the checker's history (TesseraWorld historyLines)."
	^ (world request: #historyLines) observation value
]

{ #category : #histories }
TesseraGroupTest class >> exportHistories [
	"Run each of my tests and write its history to the Transcript, framed by a line '>>> tessera-history <name>' and a line '<<< tessera-history', for the checker written apart (T27; tessera/tools/export_histories.py splits them into files). Answers how many were written. Opt-in: no test calls it."
	| names |
	names := #(#testTheDecisiveTest #testARequestCommitsOnceThroughTheGroup #testTheHomeOpensOnTheLeaderAndEveryReplicaAppliesIt).
	names do: [ :each | | test |
		test := self selector: each.
		test setUp.
		test perform: each.
		Transcript show: '>>> tessera-history ' , each asString; cr.
		test historyLines do: [ :line | Transcript show: line; cr ].
		Transcript show: '<<< tessera-history'; cr ].
	^ names size
]
