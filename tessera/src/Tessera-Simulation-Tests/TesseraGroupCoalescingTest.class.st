"TESSERA §7.2's coalescing cases for one home on a simulated group of three (TesseraGroupCase; §6.2; TesseraAttemptQueue), the home's root the shop fixture of Tessera-Homes-Tests. The slot is held by a request of another key whose entry waits for its commit, so that the deliveries sent meanwhile are received together: a burst of retries while a completion is in flight gains one observation, every retry the recorded outcome; a lookup received after an observation was evaluated is answered by the next one; a delivery of another binding joined to an attempt in progress that is refused is answered NotAdmitted(BindingNotRetained), and its retry runs on its own binding; a full group of one key is answered by digest, Committed or RequestIdConflict, and a delivery past the group bound is shed with QueueFull; a lookup queued before the attempt of an unrecorded key leaves the attempt a position of its own, and once the key is recorded one observation answers the lookup and a mutating retry, proposing nothing for the retry; a retry received while the entry resolves is answered by the next observation, by its digest."
Class {
	#name : #TesseraGroupCoalescingTest,
	#superclass : #TesseraGroupCase,
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #running }
TesseraGroupCoalescingTest >> rootClass [
	^ #TesseraShopFixture
]

{ #category : #running }
TesseraGroupCoalescingTest >> classNames [
	^ #(#TesseraShopFixture #TesseraItemFixture)
]

{ #category : #helpers }
TesseraGroupCoalescingTest >> holdTheSlotAt: aNode token: aToken [
	"A request of another key, delivered now: its entry waits for its commit, and holds the slot, while the deliveries sent a tick later wait to be received together (TesseraWorld hand:). Answers the queue its response comes back on."
	^ self deliver: (self attempt: #bytesOfSize: with: #(16) token: aToken session: bob attempt: 1) operation: #submit: at: aNode after: 0
]

{ #category : #helpers }
TesseraGroupCoalescingTest >> sell: aToken attempt: anInteger at: aNode after: someTicks [
	^ self deliver: (self attempt: #stock:count: with: #('widget' 2) token: aToken session: alice attempt: anInteger) operation: #submit: at: aNode after: someTicks
]

{ #category : #tests }
TesseraGroupCoalescingTest >> testABurstOfRetriesWhileTheCompletionIsInFlightGainsOneObservation [
	"§7.2, coalescing cases, the first: a burst of retries for a key whose completion is in flight. The log gains the completion and one observation, received together after the completion's evaluation (§6.2); every attempt receives the same recorded outcome."
	| leader completions observations queues answers |
	leader := self leader.
	completions := self countOf: #mutationCompletion.
	observations := self countOf: #strictObservation.
	queues := (1 to: 5) collect: [ :i | self sell: 't1' attempt: i at: leader after: (i = 1 ifTrue: [ 0 ] ifFalse: [ 1 ]) ].
	self runFor: 3000.
	answers := queues collect: [ :each | self responseOn: each ].
	self assert: (answers allSatisfy: [ :each | each notNil and: [ each isCommitted ] ]) description: 'every attempt is answered Committed'.
	self assert: (answers collect: [ :each | each receipt ]) asSet size equals: 1.
	self assert: (self countOf: #mutationCompletion) equals: completions + 1.
	self assert: (self countOf: #strictObservation) equals: observations + 1
]

{ #category : #tests }
TesseraGroupCoalescingTest >> testALookupReceivedAfterAnObservationWasEvaluatedIsAnsweredByTheNext [
	"§7.2, coalescing cases, the second: an attempt received after an observation was evaluated is not answered by it; the leader makes a further observation, which answers it (§6.2, 'Attempts received after that evaluation')."
	| leader observations firstQueue secondQueue first second |
	leader := self leader.
	observations := self countOf: #strictObservation.
	firstQueue := self deliver: (self attempt: #stock:count: with: #('widget' 2) token: 't9' session: alice attempt: 1) operation: #lookUp: at: leader after: 0.
	secondQueue := self deliver: (self attempt: #stock:count: with: #('widget' 2) token: 't9' session: alice attempt: 2) operation: #lookUp: at: leader after: 1.
	self runFor: 3000.
	first := self responseOn: firstQueue.
	second := self responseOn: secondQueue.
	self assert: first kind equals: #unrecorded.
	self assert: second kind equals: #unrecorded.
	self assert: second revision > first revision description: 'the second lookup is answered by the next observation'.
	self assert: (self countOf: #strictObservation) equals: observations + 2
]

{ #category : #tests }
TesseraGroupCoalescingTest >> testAnotherBindingInTheGroupIsNotAnsweredWithTheAttemptsRefusal [
	"§7.2, coalescing cases, 'Another binding in the group': while an attempt of a key waits for the slot, the same key is delivered with another binding and joins it. The attempt is refused with LimitExceeded; the joined delivery is answered NotAdmitted(BindingNotRetained), not that refusal and not QueueFull; its retry, with no attempt in progress, is evaluated on its own binding."
	| leader hold refusedQueue joinedQueue refused joined retry |
	leader := self leader.
	hold := self holdTheSlotAt: leader token: 'hold'.
	refusedQueue := self deliver: (self attempt: #bytesOfSize: with: #(65528) token: 't1' session: alice attempt: 1) operation: #submit: at: leader after: 1.
	joinedQueue := self deliver: (self attempt: #bytesOfSize: with: #(16) token: 't1' session: alice attempt: 2) operation: #submit: at: leader after: 1.
	self runFor: 3000.
	self assert: (self responseOn: hold) isCommitted.
	refused := self responseOn: refusedQueue.
	self assert: refused kind equals: #notAdmitted.
	self assert: refused text equals: #'LimitExceeded(resultBytes)'.
	joined := self responseOn: joinedQueue.
	self assert: joined kind equals: #notAdmitted.
	self assert: joined text equals: #BindingNotRetained.
	retry := self submit: (self attempt: #bytesOfSize: with: #(16) token: 't1' session: alice attempt: 3) at: leader.
	self assert: retry isCommitted
]

{ #category : #tests }
TesseraGroupCoalescingTest >> testAFullGroupIsAnsweredByDigest [
	"§7.2, coalescing cases, 'Waiting by digest': a group of 64 deliveries of one key, the attempt in progress first, then the others alternating between its binding and another; the attempt commits, and each member is answered by its own digest, Committed with the receipt or RequestIdConflict; a 65th delivery finds the group full and is shed with QueueFull (§6.2, rules 5 and 6 of §1.4). Then a group of lookups whose first presents the other binding: each member by its own digest, not by the first lookup's answer."
	| leader hold queues extra answers same other secondHold lookups lookedUp |
	leader := self leader.
	hold := self holdTheSlotAt: leader token: 'hold'.
	queues := (1 to: 64) collect: [ :i |
		self deliver: (self attempt: #stock:count: with: { 'widget'. (i odd ifTrue: [ 2 ] ifFalse: [ 3 ]) } token: 't1' session: alice attempt: i) operation: #submit: at: leader after: 1 ].
	extra := self sell: 't1' attempt: 65 at: leader after: 1.
	self runFor: 3000.
	self assert: (self responseOn: hold) isCommitted.
	answers := queues collect: [ :each | self responseOn: each ].
	same := (1 to: 64) select: [ :i | i odd ].
	other := (1 to: 64) reject: [ :i | i odd ].
	self assert: (same allSatisfy: [ :i | (answers at: i) isCommitted ]) description: 'the attempt''s binding: Committed'.
	self assert: (same collect: [ :i | (answers at: i) receipt ]) asSet size equals: 1.
	self assert: (other allSatisfy: [ :i | (answers at: i) kind = #requestIdConflict ]) description: 'another binding: RequestIdConflict'.
	self assert: (self responseOn: extra) text equals: #QueueFull.
	secondHold := self holdTheSlotAt: leader token: 'hold-2'.
	lookups := (1 to: 4) collect: [ :i |
		self deliver: (self attempt: #stock:count: with: { 'widget'. (i odd ifTrue: [ 3 ] ifFalse: [ 2 ]) } token: 't1' session: alice attempt: 100 + i) operation: #lookUp: at: leader after: 1 ].
	self runFor: 3000.
	self assert: (self responseOn: secondHold) isCommitted.
	lookedUp := lookups collect: [ :each | self responseOn: each ].
	self assert: ((lookedUp collect: [ :each | each kind ]) asArray) equals: #(#requestIdConflict #committed #requestIdConflict #committed) asArray
]

{ #category : #tests }
TesseraGroupCoalescingTest >> testALookupBeforeTheAttemptLeavesTheAttemptAPositionOfItsOwn [
	"§7.2, coalescing cases, 'A lookup before the attempt': with the slot held, a status lookup of an unrecorded key, then a mutating attempt of it. The attempt takes a position of its own and commits; the lookup is answered Unrecorded. Repeated once the key is recorded: one observation answers the lookup and the mutating retry, by its own binding, and nothing is proposed for the retry."
	| leader hold lookupQueue attemptQueue lookup attempt completions observations secondHold laterLookupQueue again retryQueue |
	leader := self leader.
	hold := self holdTheSlotAt: leader token: 'hold'.
	lookupQueue := self deliver: (self attempt: #stock:count: with: #('widget' 2) token: 't1' session: alice attempt: 1) operation: #lookUp: at: leader after: 1.
	attemptQueue := self sell: 't1' attempt: 2 at: leader after: 1.
	self runFor: 3000.
	self assert: (self responseOn: hold) isCommitted.
	lookup := self responseOn: lookupQueue.
	attempt := self responseOn: attemptQueue.
	self assert: lookup kind equals: #unrecorded.
	self assert: attempt isCommitted.
	completions := self countOf: #mutationCompletion.
	observations := self countOf: #strictObservation.
	secondHold := self holdTheSlotAt: leader token: 'hold-2'.
	laterLookupQueue := self deliver: (self attempt: #stock:count: with: #('widget' 2) token: 't1' session: alice attempt: 3) operation: #lookUp: at: leader after: 1.
	retryQueue := self sell: 't1' attempt: 4 at: leader after: 1.
	self runFor: 3000.
	self assert: (self responseOn: secondHold) isCommitted.
	again := self responseOn: laterLookupQueue.
	self assert: again receipt equals: attempt receipt.
	self assert: (self responseOn: retryQueue) receipt equals: attempt receipt.
	self assert: (self countOf: #mutationCompletion) = (completions + 1) description: 'the hold''s completion, and none for the retry'.
	self assert: (self countOf: #strictObservation) equals: observations + 1
]

{ #category : #tests }
TesseraGroupCoalescingTest >> testARetryWhileTheEntryResolvesIsAnsweredByTheNextObservation [
	"§7.2, coalescing cases, 'A retry while the entry resolves': one retry delivered after the completion's evaluation, while its commit is pending. The completion does not answer it; the retry becomes a status lookup whose observation answers it Committed with the receipt, by its digest. A retry presenting another binding is answered RequestIdConflict."
	| leader firstQueue retryQueue otherQueue first observations |
	leader := self leader.
	observations := self countOf: #strictObservation.
	firstQueue := self sell: 't1' attempt: 1 at: leader after: 0.
	retryQueue := self sell: 't1' attempt: 2 at: leader after: 1.
	otherQueue := self deliver: (self attempt: #stock:count: with: #('widget' 3) token: 't1' session: alice attempt: 3) operation: #submit: at: leader after: 1.
	self runFor: 3000.
	first := self responseOn: firstQueue.
	self assert: first isCommitted.
	self assert: (self responseOn: retryQueue) receipt equals: first receipt.
	self assert: (self responseOn: otherQueue) kind equals: #requestIdConflict.
	self assert: (self countOf: #strictObservation) = (observations + 1) description: 'one observation answers both late deliveries'
]
