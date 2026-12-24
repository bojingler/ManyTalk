"§7.3 'A delayed anchor', its last bullet (TESSERA L2522; §1.5 'Anchors', 'Verified inclusion'; TM6's slice 6d2b): the commit of an entry that records a verified inclusion (INC) held back both ways — no majority holding it eligible for 65 seconds, or the leader learning of it 65 seconds late (the world's { #holdOnProposal. 73. kind. 65000 }). The completion is retired no sooner than T_retire of real time from the inclusion, whose tick the INC carries, and as soon as the credited time allows, however late the record committed or the leader learned of it. A leader that records an inclusion before it holds the verifications that make the manifest qualify (the configuration's #includesBeforeVerifying) is caught: with the followers' checkpoint storage withheld, it retires the completion before T_retire of real time from the moment the copies could first qualify, where the ledger as §1.5 states it waits. T_retire 60 seconds, ticks of 6.4 seconds, an inclusion lag bound of 12.8 seconds; Raft ten times slower than the port's default."
Class {
	#name : #TesseraHeldInclusionTest,
	#superclass : #TesseraGroupCase,
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #running }
TesseraHeldInclusionTest >> configure: aConfiguration [
	"T_retire 60 seconds, ticks of 6.4 seconds, an inclusion lag bound of 12.8 seconds; the broken ledger for the case that must catch it (isCounterexample)."
	| base |
	base := (aConfiguration withTicksOf: 6400000 rateBound: 101 / 100) withRetirementAfter: 60000000 inclusionLag: 12800000.
	^ self isCounterexample
		ifTrue: [ base withLedgerVariant: #includesBeforeVerifying ]
		ifFalse: [ base ]
]

{ #category : #running }
TesseraHeldInclusionTest >> isCounterexample [
	"The case of the leader that records an inclusion before it holds the verifications runs a counterexample."
	^ self selector = #testAnInclusionRecordedBeforeTheVerificationsIsCaught
]

{ #category : #running }
TesseraHeldInclusionTest >> timing [
	"Raft × 10: elections after 1.5 to 3 seconds, heartbeats every half second; a stalled or slowed follower still hears the leader's heartbeats, so no election follows, and a leader stays for 100 seconds without an answer, since §7.3's cases hold every answer back for 65 (TesseraRaftNode quorumRounds; slice 7m)."
	^ #(1500 3000 500 64 200)
]

{ #category : #running }
TesseraHeldInclusionTest >> electionTicks [
	"Long enough for a leader under the slower timing."
	^ 20000
]

{ #category : #helpers }
TesseraHeldInclusionTest >> retirementCommitWithin: someTicks [
	"Run until the completion is retired, at most someTicks more, and answer when its retirement (RET) committed — a majority holding it eligible, as the run's clock records it (#eligibleMajority) —, or nil."
	| var looks var entry deadline |
	deadline := self now + someTicks.
	entry := nil.
	[ entry isNil and: [ self now < deadline ] ] whileTrue: [
		self runFor: 1000.
		entry := (self ask: #committedLog) detect: [ :each | each type = #retirement ] ifNone: [ nil ] ].
	entry ifNil: [ ^ nil ].
	^ ((self ask: #log) detect: [ :each | (each at: 2) = #eligibleMajority and: [ (each at: 3) >= entry index ] ]) first
]

{ #category : #helpers }
TesseraHeldInclusionTest >> inclusionHeldAs: aKind [
	"A completion, then its inclusion record (INC, 73) held back 65 seconds as aKind says (#validation, a late commit; #acks, late knowledge) from its proposal; runs until the hold fires and answers when the INC was proposed — its tick's reading taken then, after the leader held the verifications."
	| var fired var looks |
	self assert: (self submit: (self attempt: #replenish: with: #(5) token: 'r1' session: alice attempt: 1) at: self leader) isCommitted.
	self fault: { #holdOnProposal. 73. aKind. 65000 } asReadOnlyCopy.
	fired := nil.
	looks := 0.
	[ fired isNil and: [ looks < 60 ] ] whileTrue: [
		self runFor: 500.
		looks := looks + 1.
		fired := (self ask: #log) detect: [ :each | (each at: 2) = #fault and: [ (each at: 3) = #holdOnProposal and: [ (each at: 5) isInteger ] ] ] ifNone: [ nil ] ].
	self assert: fired notNil description: 'the inclusion record was proposed'.
	^ fired first
]

{ #category : #tests }
TesseraHeldInclusionTest >> testAnInclusionWhoseCommitIsHeldBack [
	"L2522, a late commit of the inclusion record: no majority holds it eligible for 65 seconds. The completion is retired no sooner than T_retire of real time after the inclusion record's tick, and as soon as the credited time allows once it commits — within two tick intervals of second 65."
	| included retired |
	included := self inclusionHeldAs: #validation.
	retired := self retirementCommitWithin: 120000.
	self assert: retired notNil description: 'retired'.
	self assert: retired - included >= 60000 description: 'no sooner than T_retire of real time after the inclusion'.
	self assert: retired - included <= (65000 + 12800 + 2000) description: 'as soon as the credited time allows, however late the record committed'
]

{ #category : #tests }
TesseraHeldInclusionTest >> testAnInclusionWhoseNewsIsHeldBack [
	"L2522, late knowledge of the inclusion record's commit: a majority holds it eligible at once, and the leader learns of it 65 seconds later. The completion is retired no sooner than T_retire of real time after the inclusion record's tick, and as soon as the credited time allows once the leader knows."
	| included retired |
	included := self inclusionHeldAs: #acks.
	retired := self retirementCommitWithin: 120000.
	self assert: retired notNil description: 'retired'.
	self assert: retired - included >= 60000 description: 'no sooner than T_retire of real time after the inclusion'.
	self assert: retired - included <= (65000 + 12800 + 2000) description: 'as soon as the credited time allows, however late the leader learned of it'
]

{ #category : #helpers }
TesseraHeldInclusionTest >> withheldVerifications [
	"A completion while the followers' checkpoint storage is withheld, given back 40 seconds later, so that no manifest with the copies Appendix A asks for can qualify before then: answers { when the storage came back. when the retirement committed, or nil }."
	| others back |
	others := (#(1 2 3) reject: [ :each | each = self leader ]) asReadOnlyCopy.
	others do: [ :each | self fault: { #withhold. each. true } asReadOnlyCopy ].
	self assert: (self submit: (self attempt: #replenish: with: #(5) token: 'r1' session: alice attempt: 1) at: self leader) isCommitted.
	self runFor: 40000.
	others do: [ :each | self fault: { #withhold. each. false } asReadOnlyCopy ].
	back := self now.
	^ { back. self retirementCommitWithin: 150000 }
]

{ #category : #tests }
TesseraHeldInclusionTest >> testAnInclusionWaitsForTheVerifications [
	"§1.5 'Verified inclusion': the leader records an inclusion only once it holds the verifications that make the manifest qualify. With the followers' checkpoint storage withheld for 40 seconds, the completion is retired no sooner than T_retire of real time after the storage came back."
	| result |
	result := self withheldVerifications.
	self assert: result last notNil description: 'retired'.
	self assert: result last - result first >= 60000 description: 'no sooner than T_retire after the copies could qualify'
]

{ #category : #tests }
TesseraHeldInclusionTest >> testAnInclusionRecordedBeforeTheVerificationsIsCaught [
	"L2522: 'A leader that records an inclusion before it holds the verifications must yield the counterexample.' The broken leader (#includesBeforeVerifying) records the inclusion on its own copy while the followers' storage is withheld, and retires the completion before T_retire of real time after the storage came back, before which no manifest could qualify — where testAnInclusionWaitsForTheVerifications waits."
	| result |
	result := self withheldVerifications.
	self assert: result last notNil description: 'retired'.
	self assert: result last - result first < 60000 description: 'the counterexample: retired before T_retire of real time after the verified inclusion could be'
]
