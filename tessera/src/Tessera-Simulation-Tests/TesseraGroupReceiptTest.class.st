"TESSERA §7.2's receipt cases that need a leader's replacement, on a simulated group of three (TesseraGroupCase), the home's root the shop fixture of Tessera-Homes-Tests: the largest receipt — a result exactly at the result bound, the reply lost with its leader — is answered byte for byte after the leader is replaced; a status lookup whose observation committed and whose leader stopped before it replied is answered by a new observation, the old reply never reconstructed; an attempt sent while the group elects is answered honestly, never with an outcome the log does not hold."
Class {
	#name : #TesseraGroupReceiptTest,
	#superclass : #TesseraGroupCase,
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #running }
TesseraGroupReceiptTest >> classNames [
	^ #(#TesseraShopFixture #TesseraItemFixture)
]

{ #category : #helpers }
TesseraGroupReceiptTest >> observationsInLog [
	^ ((self ask: #committedLog) select: [ :each | each type = #strictObservation ]) size
]

{ #category : #running }
TesseraGroupReceiptTest >> rootClass [
	^ #TesseraShopFixture
]

{ #category : #tests }
TesseraGroupReceiptTest >> testALookupLostWithItsLeaderIsAnsweredByANewObservation [
	"§7.2, receipt cases, lost with the leader: a status lookup's observation commits and its leader stops before it replies; no reply is reconstructed, and the retry is answered by a new observation, with the status that observation finds."
	| first second committed before answer |
	first := self leader.
	committed := self submit: (self attempt: #stock:count: with: #('widget' 2) token: 't1' session: alice attempt: 1) at: first.
	self assert: committed isCommitted.
	before := self observationsInLog.
	self arm: #beforeReply at: first.
	self assert: (self lookUp: (self attempt: #stock:count: with: #('widget' 2) token: 't1' session: alice attempt: 2) at: first) isNil description: 'the leader stopped before it replied'.
	second := self leader.
	answer := self lookUp: (self attempt: #stock:count: with: #('widget' 2) token: 't1' session: alice attempt: 3) at: second.
	self assert: answer isCommitted.
	self assert: answer receipt equals: committed receipt.
	self assert: self observationsInLog = (before + 2) description: 'the lost observation, and the new one that answered the retry'
]

{ #category : #tests }
TesseraGroupReceiptTest >> testAnAttemptDuringTheElectionIsAnsweredHonestly [
	"§2.5, §1.4: while no leader is established, a delivery is answered non-authoritatively (a redirect, OutcomeUnknown) or not at all, never with an outcome the log does not hold; once a leader leads, the key runs."
	| first other early late |
	first := self leader.
	other := (#(1 2 3) reject: [ :each | each = first ]) first.
	self fault: { #crash. first } asReadOnlyCopy.
	early := self request: (self attempt: #stock:count: with: #('widget' 1) token: 't1' session: alice attempt: 1) operation: #submit: at: other.
	self assert: (early isNil or: [ #(#redirect #outcomeUnknown #committed) includes: early kind ]) description: 'no authoritative answer it could not stand by'.
	late := self submit: (self attempt: #stock:count: with: #('widget' 1) token: 't1' session: alice attempt: 2) at: self leader.
	self assert: late isCommitted.
	(early notNil and: [ early isCommitted ]) ifTrue: [ self assert: early receipt equals: late receipt ]
]

{ #category : #tests }
TesseraGroupReceiptTest >> testTheLargestReceiptIsAnsweredAfterTheLeadersReplacement [
	"§7.2, receipt cases, the largest receipt: a result exactly at the result bound commits; its leader stops after applying it and before it replies, so the reply is lost; once a new leader leads, the retry is Committed with the receipt byte for byte, as a status lookup of the key finds it."
	| first second retry lookup |
	first := self leader.
	self arm: #beforeReply at: first.
	self assert: (self submit: (self attempt: #bytesOfSize: with: #(65527) token: 't1' session: alice attempt: 1) at: first) isNil.
	self deny: (self isUp: first).
	second := self leader.
	retry := self submit: (self attempt: #bytesOfSize: with: #(65527) token: 't1' session: alice attempt: 2) at: second.
	self assert: retry isCommitted.
	self assert: retry outcome size = TesseraProfile resultBound description: 'the RES exactly at the result bound'.
	lookup := self lookUp: (self attempt: #bytesOfSize: with: #(65527) token: 't1' session: alice attempt: 3) at: second.
	self assert: lookup receipt = retry receipt description: 'the receipt, byte for byte'
]
