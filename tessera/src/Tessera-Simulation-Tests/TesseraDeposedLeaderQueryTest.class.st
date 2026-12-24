"A failure from a deposed leader (TESSERA §7.2 L2319–L2323; §2.3, 'A failure is ordered as a result is'; TM5's slice 5h3), beside TesseraGroupTest testAFailureFromADeposedLeaderIsUnavailable, which runs the case with a failure the application signals, a store and a read: the case's leader L1 is cut off from the other voters with its callers' channels open (partitionFrom:), and a new leader commits a turn that changes what L1's state would decide. L1 then evaluates a strict query against its own state and finds a failure that the new state no longer gives — NotYetPublished for an object the new leader published (a query to that object, which L1 does not hold), UndeclaredRead through a field the new leader emptied, MutationRequiresRequest through a field the new leader changed — but its NoOp cannot commit, so it answers none of them: each is answered Unavailable, once L1 has proposed its NoOp and lost its leadership (assertNoFailure:), where a leader that answered a failure without its NoOp would answer the failure. The group logs no NoOp and no observation for them, and once the partition heals every answered failure could be ordered after every commit that completed before its query began, since none was answered."
Class {
	#name : #TesseraDeposedLeaderQueryTest,
	#superclass : #TesseraGroupCase,
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #helpers }
TesseraDeposedLeaderQueryTest >> assertNoFailure: aResponse [
	"aResponse, the deposed leader's answer to a query, is no failure, no MutationRequiresRequest, no result and no OutcomeUnknown, but Unavailable: the leader evaluated the query and proposed its NoOp, which could not commit (§2.3: a failure is answered only once its NoOp has committed). A leader that answered the failure without its NoOp would fail here."
	self assert: (aResponse notNil and: [ aResponse kind = #unavailable ]) description: 'not Unavailable from a leader that commits nothing: ' , aResponse printString , ' ' , (aResponse ifNotNil: [ :r | r text printString ]) printString
]

{ #category : #helpers }
TesseraDeposedLeaderQueryTest >> deposedAnswerOf: someBytes at: aNode [
	"Deliver the strict query someBytes to aNode, the cut-off leader, run the world for two seconds, heal the partition and run three more: the response its caller received, or nil."
	| replies |
	replies := self deliver: someBytes operation: #query: at: aNode after: 0.
	self runFor: 2000.
	self fault: { #heal } asReadOnlyCopy.
	self runFor: 3000.
	^ self responseOn: replies
]

{ #category : #helpers }
TesseraDeposedLeaderQueryTest >> partitionFrom: aNode [
	"Cut aNode, the leader, off from the other voters, its callers' channels open, and run the world until the others elect a leader: that leader."
	| others |
	others := (#(1 2 3) reject: [ :each | each = aNode ]) asArray asReadOnlyCopy.
	self fault: { #partition. { { aNode } asReadOnlyCopy. others } asReadOnlyCopy } asReadOnlyCopy.
	self runFor: 2000.
	^ ((self ask: #leaders) detect: [ :each | others includes: each first ]) first
]

{ #category : #helpers }
TesseraDeposedLeaderQueryTest >> publishCatalogueAt: aConfiguration root: aRoot [
	"A catalogue of one entry published at aConfiguration's home, whose root is aRoot, by Alice's request delivered to the leader's replica of that home and applied at every replica: a stand-in of it."
	| replies response |
	replies := SharedQueue new: 4.
	(world request: #invoke:operation:node:home:at:replyTo: withArguments: {
		Tessera attemptOn: aRoot reading: #() testing: #() requestId: (alice requestId: 'catalogue') send: #publishCatalogue:of: withArguments: #(1 8) attempt: 1.
		#submit:. self leader. aConfiguration home. self now. replies reference } asReadOnlyCopy) observation value.
	self runFor: 3000.
	response := self responseOn: replies.
	self assert: (response notNil and: [ response isCommitted ]) description: 'not committed: ' , response printString.
	self runFor: 1000.
	^ RemoteStandIn for: (Smalltalk at: #TesseraShelfFixture) oid: response result oid timeline: 1
]

{ #category : #helpers }
TesseraDeposedLeaderQueryTest >> queryOf: aSelector to: anOid [
	"The canonical bytes of a strict query of aSelector, with no arguments and no declared dependencies, to the object of OID anOid (R6)."
	^ TesseraTce encode: (TesseraRecords queryReceiver: (TesseraQualifiedReference timeline: 1 oid: anOid) operation: (TesseraRecords sendOperation: aSelector) arguments: #() declared: #())
]

{ #category : #helpers }
TesseraDeposedLeaderQueryTest >> submit: aSelector with: someArguments token: aToken at: aNode [
	"Alice's first attempt of aSelector at the case's root, declaring nothing, delivered to aNode: its response, committed."
	| response |
	response := self submit: (self attempt: aSelector with: someArguments token: aToken session: alice attempt: 1) at: aNode.
	self assert: (response notNil and: [ response isCommitted ]) description: 'not committed: ' , response printString.
	^ response
]

{ #category : #tests }
TesseraDeposedLeaderQueryTest >> testAMutationFromADeposedLeaderIsUnavailable [
	"§7.2 L2321: the root's field holds a mutable shelf of this home, into which a query stores; the new leader's turn empties the field, which decides whether the query would mutate. L1, in whose state the field still holds the shelf, finds MutationRequiresRequest; it must not answer that, and answers Unavailable or nothing."
	| first noOps second answer |
	self submit: #keepNewShelf with: #() token: 'shelf' at: self leader.
	self runFor: 1000.
	first := self leader.
	noOps := self countOf: #noOp.
	second := self partitionFrom: first.
	self submit: #keep: with: { nil } token: 'empty' at: second.
	answer := self deposedAnswerOf: (self queryOf: #relabelKept to: root oid) at: first.
	self assertNoFailure: answer.
	self assert: noOps equals: (self countOf: #noOp)
]

{ #category : #tests }
TesseraDeposedLeaderQueryTest >> testANotYetPublishedFailureFromADeposedLeaderIsUnavailable [
	"§7.2 L2320: the new leader commits a turn that publishes a deeply immutable catalogue X, and the caller, told Committed, sends L1 a strict query that tests X's flag. L1 holds nothing under X, so its evaluation fails NotYetPublished; it must not answer that, since its NoOp cannot commit, and answers Unavailable or nothing. Healed, the group's leader answers the same query true."
	| first noOps observations second x answer healed |
	first := self leader.
	noOps := self countOf: #noOp.
	observations := self countOf: #strictObservation.
	second := self partitionFrom: first.
	x := (self submit: #publishCatalogue:of: with: #(1 8) token: 'x' at: second) result oid.
	answer := self deposedAnswerOf: (self queryOf: #isDeeplyImmutable to: x) at: first.
	self assertNoFailure: answer.
	self assert: noOps equals: (self countOf: #noOp).
	self assert: observations equals: (self countOf: #strictObservation).
	healed := self request: (self queryOf: #isDeeplyImmutable to: x) operation: #query: at: self leader.
	self assert: (healed notNil and: [ healed kind = #read ]) description: 'not read once healed: ' , healed printString.
	self assert: true equals: healed value
]

{ #category : #tests }
TesseraDeposedLeaderQueryTest >> testAnUndeclaredReadFromADeposedLeaderIsUnavailable [
	"§7.2 L2321: the root's field holds a catalogue of a second home, which a query reads without declaring it; the new leader's turn empties the field, so that the query no longer reaches it. L1, in whose state the field still holds it, finds UndeclaredRead; it must not answer that, and answers Unavailable or nothing."
	| otherConfiguration other otherRoot catalogue first noOps second answer |
	otherConfiguration := self newHomeConfiguration.
	other := self openHome: otherConfiguration.
	otherRoot := RemoteStandIn for: (Smalltalk at: self rootClass) oid: other oid timeline: 1.
	catalogue := self publishCatalogueAt: otherConfiguration root: otherRoot.
	self submit: #keep: with: { catalogue } token: 'keep' at: self leader.
	self runFor: 1000.
	first := self leader.
	noOps := self countOf: #noOp.
	second := self partitionFrom: first.
	self submit: #keep: with: { nil } token: 'empty' at: second.
	answer := self deposedAnswerOf: (self queryOf: #labelOfKept to: root oid) at: first.
	self assertNoFailure: answer.
	self assert: noOps equals: (self countOf: #noOp)
]

{ #category : #running }
TesseraDeposedLeaderQueryTest >> rootClass [
	^ #TesseraShopFixture
]

{ #category : #running }
TesseraDeposedLeaderQueryTest >> classNames [
	^ #(#TesseraShopFixture #TesseraItemFixture #TesseraShelfFixture)
]

{ #category : #running }
TesseraDeposedLeaderQueryTest >> timing [
	"The leader is cut off from the others and must lead still when the queries reach it (patientTiming)."
	^ self patientTiming
]
