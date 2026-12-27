"TESSERA §7.2's one-home cases on the example of §1.2 (TesseraExampleDeployment): each test deploys a stock of one item and two buyers, alice and bob, with sessions of their own; races are deliveries sent side by side to the home's actor and answered in its serial order. The sequential model (TesseraStockModel) replays the log's transitions on a plain Integer, knowing only the operations' specification, and must explain every recorded outcome, the stock and the outbox."
Class {
	#name : #TesseraExampleTest,
	#superclass : #TestCase,
	#instVars : [ 'deployment', 'alice', 'bob' ],
	#category : 'Tessera-Examples-Tests'
}

{ #category : #helpers }
TesseraExampleTest >> deliver: aSession token: aToken send: aSelector withArguments: someArguments attempt: anInteger [
	"A delivery sent and not waited for: its Task."
	^ deployment home request: #submit: with: (Tessera attemptOn: deployment stock requestId: (aSession requestId: aToken) send: aSelector withArguments: someArguments attempt: anInteger)
]

{ #category : #helpers }
TesseraExampleTest >> instructionsInOutbox [
	^ (deployment outboxItems collect: [ :each | TesseraValues valueOf: ((TesseraTce decode: (each at: 3)) at: 7) ]) asArray
]

{ #category : #helpers }
TesseraExampleTest >> sellTask: anOrderId for: aSession [
	^ self deliver: aSession token: anOrderId send: #sellOneFor: withArguments: { anOrderId } attempt: 1
]

{ #category : #running }
TesseraExampleTest >> setUp [
	deployment := TesseraExampleDeployment withStock: 1.
	alice := deployment sessionFor: 'alice'.
	bob := deployment sessionFor: 'bob'
]

{ #category : #tests }
TesseraExampleTest >> testAConcurrentRetryOfOneKeyReservesOnce [
	| first second |
	deployment replenish: 4 token: 'more'.
	first := self deliver: alice token: 'order-a' send: #sellOneFor: withArguments: { 'order-a' } attempt: 1.
	second := self deliver: alice token: 'order-a' send: #sellOneFor: withArguments: { 'order-a' } attempt: 2.
	self assert: first observation value isCommitted.
	self assert: second observation value isCommitted.
	self assert: first observation value receipt = second observation value receipt description: 'one key, one transition, one receipt (§1.4)'.
	self assert: deployment stock count = 4 description: 'retry cannot reserve twice (§7.2)'.
	self assert: self instructionsInOutbox equals: { #(#shipOrder 'order-a') asArray }
]

{ #category : #tests }
TesseraExampleTest >> testALaterStrictReadSeesTheSale [
	self assert: (deployment sell: 'order-a' for: alice) equals: 0.
	self assert: deployment stock count = 0 description: 'a read begun after the winner''s known completion cannot see the original stock (§7.2)'
]

{ #category : #tests }
TesseraExampleTest >> testARejectedTurnPublishesNothingOfWhatItDid [
	| reason |
	reason := [ Tessera atomicOn: deployment stock requestId: (alice requestId: 'order-x') send: #sellOneThenChangeMindFor: withArguments: { 'order-x' } ]
		on: TesseraRejected
		do: [ :e | e return: e reason ].
	self assert: reason equals: 1.
	self assert: deployment stock count = 1 description: 'the written field is not published (§7.2)'.
	self assert: deployment stock notes isNil description: 'nor the allocated object'.
	self assert: deployment outboxItems isEmpty description: 'nor the instruction'
]

{ #category : #tests }
TesseraExampleTest >> testTheHistoryIsExplainedByASequentialModel [
	| tasks answers model sold |
	deployment replenish: 2 token: 'more'.
	tasks := {
		self sellTask: 'a1' for: alice.
		self sellTask: 'b1' for: bob.
		self sellTask: 'a2' for: alice.
		self sellTask: 'b2' for: bob.
		self deliver: alice token: 'a1' send: #sellOneFor: withArguments: { 'a1' } attempt: 2 }.
	answers := (tasks collect: [ :each | each observation value ]) asArray.
	model := TesseraStockModel new.
	model replay: deployment entries.
	sold := (answers copyFrom: 1 to: 4) select: [ :each | each isCommitted ].
	self assert: sold size = 3 description: 'three items, four buyers'.
	self assert: model mismatches isEmpty description: 'every recorded outcome is the model''s'.
	self assert: model count equals: deployment stock count.
	self assert: (answers at: 5) receipt = (answers at: 1) receipt description: 'the retry of a1 answers a1''s receipt'.
	self
		assert: ((self instructionsInOutbox collect: [ :each | each last ]) asArray sorted: [ :x :y | x <= y ])
		equals: (model shipped asArray sorted: [ :x :y | x <= y ])
]

{ #category : #tests }
TesseraExampleTest >> testTheLosingRejectionSurvivesReplenishment [
	| lost again |
	deployment sell: 'order-a' for: alice.
	lost := [ deployment sell: 'order-b' for: bob ] on: TesseraRejected do: [ :e | e return: e outcome ].
	deployment replenish: 5 token: 'more'.
	again := [ deployment sell: 'order-b' for: bob ] on: TesseraRejected do: [ :e | e return: e outcome ].
	self assert: again = lost description: 'the losing rejection does not change after replenishment (§7.2)'.
	self assert: (deployment sell: 'order-c' for: bob) equals: 4.
	self assert: self instructionsInOutbox equals: { #(#shipOrder 'order-a') asArray. #(#shipOrder 'order-c') asArray }
]

{ #category : #tests }
TesseraExampleTest >> testTwoBuyersRaceForTheLastItem [
	| a b answers winners losers winnerOrder |
	a := self sellTask: 'order-a' for: alice.
	b := self sellTask: 'order-b' for: bob.
	answers := { a observation value. b observation value }.
	winners := answers select: [ :each | each isCommitted ].
	losers := answers select: [ :each | each isRejected ].
	self assert: winners size = 1 description: 'both buyers cannot win (§7.2)'.
	self assert: losers size equals: 1.
	self assert: winners first result equals: 0.
	self assert: losers first detail equals: #(#signal #TesseraSoldOut 'sold out') asArray.
	self assert: deployment stock count equals: 0.
	winnerOrder := answers first isCommitted ifTrue: [ 'order-a' ] ifFalse: [ 'order-b' ].
	self assert: self instructionsInOutbox equals: { { #shipOrder. winnerOrder } }
]

{ #category : #tests }
TesseraExampleTest >> testTheExampleInItsOwnText [
	"TESSERA §1.2's example as written, its block shipped to the home (decision T22; TesseraExampleDeployment class >> reserveFrom:requestId:orderId:): the reservation, the recorded value of remaining and the shipment instruction are one transition; the same request again answers its recorded result and writes no entry; the next buyer is answered sold out, with no shipment."
	| entries sold |
	self assert: (deployment reserve: 'order-1' for: alice) equals: 0.
	self assert: self instructionsInOutbox equals: { TesseraShipOrder for: 'order-1' }.
	entries := deployment entries size.
	self assert: (deployment reserve: 'order-1' for: alice) = 0 description: 'the same request again answers its recorded result'.
	self assert: deployment entries size = (entries + 1) description: 'and is not run again: one logged observation of its status answers it (§6.2)'.
	sold := [ deployment reserve: 'order-2' for: bob ] on: TesseraRejected do: [ :e | e return: e detail ].
	self assert: sold equals: #(#signal #TesseraSoldOut 'sold out') asArray.
	self assert: deployment stock count equals: 0.
	self assert: self instructionsInOutbox equals: { TesseraShipOrder for: 'order-1' }
]

{ #category : #running }
TesseraExampleTest >> tearDown [
	"Drop the deployment's route, so that its actors can be reclaimed."
	deployment ifNotNil: [ :each | each close ]
]

{ #category : #tests }
TesseraExampleTest >> testABurstOfRetriesWhileTheCompletionIsInFlight [
	"TESSERA §7.2, the coalescing cases, on TM1's one-replica home: a burst of retries of one key while its completion is in flight; every attempt receives the same recorded outcome. The one serial actor receives each delivery in a turn of its own and its log commits at once, so each retry finds the key recorded and is answered by an observation of its status — one per commit round (§6.2); retries that wait together are answered by one observation on a group (TesseraGroupCoalescingTest)."
	| entries deliveries responses |
	deployment replenish: 4 token: 'more'.
	entries := deployment entries size.
	deliveries := (1 to: 8) collect: [ :i | self deliver: alice token: 'order-a' send: #sellOneFor: withArguments: { 'order-a' } attempt: i ].
	responses := (deliveries collect: [ :each | each observation value ]) asArray.
	self assert: (responses allSatisfy: [ :each | each isCommitted ]).
	self assert: (responses allSatisfy: [ :each | each receipt = responses first receipt ]) description: 'one key, one transition, one receipt (§1.4)'.
	self assert: deployment entries size = (entries + 8) description: 'the completion, and one observation for each retry, each in a commit round of its own'.
	self assert: deployment stock count equals: 4.
	self assert: self instructionsInOutbox equals: { #(#shipOrder 'order-a') asArray }
]

{ #category : #tests }
TesseraExampleTest >> testAnotherBindingBesideTheAttemptIsAConflict [
	"TESSERA §6.2, 'what remains of a group': a delivery under the key with another binding, sent while the first attempt is in flight, is not answered by its completion as a retry is: it is a RequestIdConflict (§1.4), and records nothing."
	| entries first other |
	entries := deployment entries size.
	first := self deliver: alice token: 'order-a' send: #sellOneFor: withArguments: { 'order-a' } attempt: 1.
	other := self deliver: alice token: 'order-a' send: #sellOneFor: withArguments: { 'order-b' } attempt: 2.
	self assert: first observation value isCommitted.
	self assert: other observation value kind equals: #requestIdConflict.
	self assert: deployment entries size = (entries + 2) description: 'the conflict is answered by an observation of the key''s status, and records nothing of its own (§6.2)'.
	self assert: self instructionsInOutbox equals: { #(#shipOrder 'order-a') asArray }
]

{ #category : #tests }
TesseraExampleTest >> testAnAttemptAfterALookupIsNotAnsweredByIt [
	"TESSERA §7.2, the coalescing cases: an attempt received after an observation was evaluated is not answered by that observation. A status lookup sent just before the attempt finds the key unrecorded; the attempt then runs and commits; a later lookup finds its receipt."
	| attempt lookup request committed after |
	attempt := Tessera attemptOn: deployment stock requestId: (alice requestId: 'order-a') send: #sellOneFor: withArguments: { 'order-a' } attempt: 1.
	lookup := deployment home request: #lookUp: with: attempt.
	request := deployment home request: #submit: with: attempt.
	self assert: lookup observation value kind equals: #unrecorded.
	committed := request observation value.
	self assert: committed isCommitted.
	after := (deployment home request: #lookUp: with: attempt) observation value.
	self assert: after isCommitted.
	self assert: after receipt equals: committed receipt
]

{ #category : #tests }
TesseraExampleTest >> testTheWalkTellsItsSevenSteps [
	"TesseraExampleDeployment walk, the first command of TESSERA's README after the installation: it reads the log's records, so that a change of their form shows here."
	| lines digest |
	lines := OrderedCollection new.
	digest := TesseraExampleDeployment walkSaying: [ :line | lines add: line ].
	self assert: digest size equals: 96.
	self assert: lines size equals: 7.
	1 to: 7 do: [ :i | self assert: ((lines at: i) startsWith: i printString , '. ') ].
	self assert: ((lines at: 2) includesSubstring: 'Alice: committed, answer 0. Bob: rejected').
	self assert: ((lines at: 3) includesSubstring: 'Alice: committed, answer 0, the same receipt: true. Bob: rejected').
	self assert: ((lines at: 4) includesSubstring: '1 -> 0') description: 'the sale''s new version: count, field 1, is 0'.
	self assert: ((lines at: 6) includesSubstring: 'the same state digest: true')
]
