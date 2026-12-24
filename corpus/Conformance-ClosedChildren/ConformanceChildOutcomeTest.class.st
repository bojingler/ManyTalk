"The structured-outcome row of closed children (spec §20.3–20.10, §8.9, §11.6; ADR-020 D.4, E.4,
E.6, H.4, R.1): parent recovery after mixed child outcomes — a success, a failure and two siblings
the derived decision cancels — committing the successful child's contribution and the recovery
while the failed and cancelled children's mutations stay absent (F-34.3-004). The callbacks are
class-side methods that name their processes for their logical positions; the transaction runs in
the test process, since no script holds it. Collections nested in a member are
ConformanceNestedChildrenTest's.

Written by WS-D6's round 1; skipped until WS-F4.1 (transaction-compatible collections with M6a's
serial members, the acceptor and the derived decision, ADR-020 D, E, H) had merged, and runs since,
with M6b's members run ahead too (WS-F4.2's window)."
Class {
	#name : #ConformanceChildOutcomeTest,
	#superclass : #ConformanceClosedChildCase,
	#category : 'Conformance-ClosedChildren'
}

{ #category : #callbacks }
ConformanceChildOutcomeTest class >> mixedOutcomeAt: anInteger cells: cells [
	"F-34.3-004's callback at logical position anInteger (0 to 3): it writes its own cell; position
	1 then fails. Positions 2 and 3 run only when they start ahead of position 1's establishment —
	in M6a they never start, the derived decision settling them cancelled without running (ADR-020
	E.4) —, and then they wait for that decision, so that neither completes before it: whatever they
	wrote is discarded with their cancellation (F.3)."
	ConformanceClosedChildCase memberAt: anInteger.
	cells at: anInteger + 1 put: #written.
	anInteger = 1 ifTrue: [ (ConformanceChildFailure payload: anInteger) signal: 'position 1 fails' ].
	anInteger > 1 ifTrue: [ ConformanceClosedChildCase spinUntilCancelled ].
	^ anInteger
]

{ #category : #tests }
ConformanceChildOutcomeTest >> testParentRecoveryAfterMixedChildOutcomes [
	<conforms: 'F-34.3-004'>
	| cells recovery outcome |
	"§34.3 'parent recovery after mixed child outcomes' (§20.8, §20.10, §20.7, §8.9; ADR-020 D.4,
	E.4, E.6, H.4): inside Transaction atomic: a parallelCollect: over four positions — position 0
	writes a cell and succeeds, position 1 writes a cell and fails, positions 2 and 3 are cancelled
	by the decision derived from position 1's established failure —, and the parent's on:
	CollectionFailure do: writes a recovery cell and returns. After the outer commit position 0's
	write and the recovery are committed, position 1's write and anything of positions 2 and 3 are
	absent, and the non-resumable aggregate named input position 2 — position 1, 0-based — with
	the cancellation retained (§8.9: failure with cancellation). Positions 2 and 3 never complete
	before the decision, so the outcome is the same with members run ahead (M6b)."
	cells := SharedStorage size: 4 initial: #untouched.
	recovery := self newCell: #none.
	outcome := Transaction atomic: [
		[ #(0 1 2 3) parallelCollect: [ :i | ConformanceChildOutcomeTest mixedOutcomeAt: i cells: cells ].
		  #noFailure ]
			on: CollectionFailure
			do: [ :failure |
				recovery at: 1 put: #recovered.
				failure return: {
					failure positions asArray.
					(failure failures collect: [ :each | each messageText ]) asArray.
					failure cancellation notNil.
					failure isResumable } ] ].
	self assert: #(2) asArray equals: (outcome at: 1).
	self assert: #('position 1 fails') asArray equals: (outcome at: 2).
	self assert: (outcome at: 3).
	self deny: (outcome at: 4).
	self assert: #written equals: (cells at: 1).
	self assert: #untouched equals: (cells at: 2).
	self assert: #untouched equals: (cells at: 3).
	self assert: #untouched equals: (cells at: 4).
	self assert: #recovered equals: (recovery at: 1)
]
