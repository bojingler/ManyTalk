"What the old group had finished, and thrown the results away of, when its voters are found after the new group has gone on without it (TesseraReconciliation endedOf:since:from:through:; the decision T93; TM9's slice 9g5). T_retire, a day, is scaled to a minute."
Class {
	#name : #TesseraEndedRequestsTest,
	#superclass : #TesseraRestorationCase,
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #running }
TesseraEndedRequestsTest >> configure: aConfiguration [
	^ ((super configure: aConfiguration) withTicksOf: 6400000 rateBound: 101 / 100) withRetirementAfter: 60000000 inclusionLag: 12800000
]

{ #category : #tests }
TesseraEndedRequestsTest >> testAChangeWhoseResultWasDiscardedIsSaid [
	"r2 was committed after the backup, and its result discarded. No finding can be recorded without it, and the home goes on answering that it does not know; the deployment hears of r2, and of what it asked for as long as a log has its entry, which here none has. r1, which the backup holds, is not among them."
	| ended words stream asked |
	self assert: (self replenish: 5 token: 'r1' as: alice) isCommitted.
	self backUp.
	self assert: (self replenish: 7 token: 'r2' as: alice) isCommitted.
	self runFor: 120000.
	self assert: (self lookUp: 'r2' as: alice) kind equals: #retiredRequest.
	self restoreReading: #().
	self activate.
	self readLater: #(1 2 3).
	self assert: ((self reportOn: configuration home) at: 5) isEmpty.
	self reconcile.
	self assert: (self queryAt: self leader selector: #count with: #()) result equals: 5.
	self assert: (self lookUp: 'r2' as: alice) kind equals: #outcomeUnknown.
	ended := reconciliation endedOf: 1 since: installed from: 1 through: alice session.
	self assert: (ended first collect: [ :each | each first ]) asArray equals: { alice session }.
	self assert: (reconciliation endedOf: 1 since: installed from: alice session + 1 through: alice session + 9) first isEmpty.
	asked := self attempt: #replenish: with: #(7) token: 'r2' session: alice attempt: 1.
	stream := WriteStream on: String new.
	TesseraRestorer new putEnded: ended on: stream; putEnded: { { { 7. asked key. asked binding } }. { { 3. 4 } } } on: stream.
	words := stream contents collect: [ :each | each isSeparator ifTrue: [ Character space ] ifFalse: [ each ] ].
	self assert: (words includesSubstring: 'MISSING, AND ITS RESULT IS KEPT NOWHERE, so carried out or refused: a request of alice, session ' , alice session printString , ', token r2     it asked for (1 replenish:) with (7)') description: words.
	self assert: (words includesSubstring: 'a request under the session ' , alice session printString , ' of which no log has the entry any more     what it asked for stands in no log that was read') description: words.
	self assert: (words includesSubstring: 'MAY BE MISSING, since the old group had closed them and kept no request of theirs: whatever ran after the backup under the sessions 3 to 4') description: words
]
