"§7.6 L2669, the broken recipient that marks an effect ID seen before it creates the order (TESSERA §6.4.2 L1644: 'Writing ""seen"" before creating the order is not equivalent'; TM6's slice 6j; the ground is TesseraDispatchCase's, with the test recipient of mode #seenBeforeCreate). It stops once after marking the ID seen and before creating the order; the leader, which cannot tell that from a lost reply, retries under the same effect ID as §6.4.2 allows for a recipient that offers createIfAbsent, and the retry is answered #exists: the item is resolved and compacted, and no order was ever made. The run shows the counterexample a dispatcher cannot pass, which an idempotent recipient under a lost reply does not show (TesseraDispatchTest). The case runs a broken double, so its history is left out of the export of every case (isCounterexample)."
Class {
	#name : #TesseraSeenBeforeCreateTest,
	#superclass : #TesseraDispatchCase,
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #running }
TesseraSeenBeforeCreateTest >> recipientMode [
	"The defect of §7.6 L2669."
	^ #seenBeforeCreate
]

{ #category : #running }
TesseraSeenBeforeCreateTest >> isCounterexample [
	"The recipient is a broken double: its run is a counterexample."
	^ true
]

{ #category : #tests }
TesseraSeenBeforeCreateTest >> testARecipientThatMarksSeenBeforeCreatingLosesTheOrder [
	"The recipient stops after marking the effect ID seen and before creating the order; the leader's retry under the same ID is answered #exists, and the item is resolved and compacted with no order at the recipient: the counterexample, an #exists answer for an ID that no call created."
	| sale id answers |
	self fault: #(#recipient #crashBetweenSeenAndCreate).
	self assert: (self replenish: 2 token: 'r1') isCommitted.
	sale := self sell: 's1'.
	self assert: sale isCommitted.
	id := (self effectIdsOf: sale) first.
	self runFor: 12000.
	(1 to: 3) do: [ :node | self assert: (self statesAt: node) isEmpty description: 'resolved and compacted' ].
	self assert: (self journalRecordOf: id) first equals: #acknowledged.
	self assert: (self ordersOf: id) isEmpty description: 'the counterexample: no order was made'.
	answers := ((self ask: #log) select: [ :each | (each at: 2) = #dispatch and: [ (each at: 4) = #recipient ] ]) collect: [ :each | each last first ].
	self assert: answers last equals: #exists.
	self deny: (answers includes: #created)
]
