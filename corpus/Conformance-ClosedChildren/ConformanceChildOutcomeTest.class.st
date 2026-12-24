"The structured-outcome rows of closed children (spec §20.3–20.10, §8.9, §11.6, §4.22.9; ADR-020
D.4, E.4, E.6, H.4, H.6, R.1): parent recovery after mixed child outcomes — a success, a failure
and two siblings the derived decision cancels — committing the successful child's contribution
and the recovery while the failed and cancelled children's mutations stay absent (F-34.3-004),
and nested parallel collections inside a transaction (ADR-020 Context, D35 question 6; the revision
of 2026-12-24 withdrew their row F-34.3-194 for F-34.3-380 to F-34.3-385, of which they show
parts): the nested members' writes committing with the outer transaction, a
grandchild's handled failure discarding that grandchild's writes only, and an outer abort
discarding everything. The callbacks are class-side methods that name their processes for their
logical positions; the transactions run in the test process, since no script holds them.

Written by WS-D6's round 1; every test skipped until WS-F4.1 (transaction-compatible collections
with M6a's serial members, nested operations, the acceptor and the derived decision, ADR-020 D,
E, H) had merged, and runs since, with M6b's members run ahead too (WS-F4.2's window)."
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

{ #category : #callbacks }
ConformanceChildOutcomeTest class >> member: anInteger cells: memberCells grandchildren: grandCells failing: aPair [
	"The nested collections' member at input position anInteger (1 to 3): it writes its cell, then runs a
	parallelCollect: of its own over three grandchildren — members of a nested family whose parent
	is this member (ADR-020 H.6) — each writing its cell of grandCells; the grandchild aPair ({
	member. grandchild }) fails after its write, and its member handles the nested CollectionFailure
	and goes on. The failing grandchild is the last of its operation, so that no derived
	cancellation of a sibling blurs which writes its failure discards."
	| nested |
	ConformanceClosedChildCase memberAt: anInteger - 1.
	memberCells at: anInteger put: #member.
	nested := [ (1 to: 3) parallelCollect: [ :j |
				grandCells at: anInteger - 1 * 3 + j put: #grandchild.
				(anInteger = (aPair at: 1) and: [ j = (aPair at: 2) ])
					ifTrue: [ Error signal: 'the grandchild fails' ].
				j ].
			#allSucceeded ]
		on: CollectionFailure
		do: [ :failure | failure return: #handled ].
	^ nested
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

{ #category : #tests }
ConformanceChildOutcomeTest >> testNestedCollectionsCommitWithTheOuterTransaction [
	| memberCells grandCells answers |
	"Nested parallel collections inside a transaction (§20.1, §4.22.9, §4.22.11's
	transactional rollback; ADR-020 H.6; tested unconditionally, D35 question 6): inside
	Transaction atomic: three callbacks each run a parallelCollect: of their own over three
	grandchildren. Every member's and grandchild's write commits with the outer transaction but the
	write of grandchild 3 of member 2, which fails: its member handles the nested CollectionFailure,
	so the failure discards that grandchild's write only — its siblings' writes, established before
	it, stay — and the member and the transaction go on."
	memberCells := SharedStorage size: 3 initial: #untouched.
	grandCells := SharedStorage size: 9 initial: #untouched.
	answers := Transaction atomic: [
		#(1 2 3) parallelCollect: [ :i |
			ConformanceChildOutcomeTest member: i cells: memberCells grandchildren: grandCells failing: #(2 3) ] ].
	self assert: #(#allSucceeded #handled #allSucceeded) asArray equals: answers asArray.
	self assert: #(#member #member #member) asArray equals: ((1 to: 3) collect: [ :i | memberCells at: i ]) asArray.
	self
		assert: #(#grandchild #grandchild #grandchild #grandchild #grandchild #untouched #grandchild #grandchild #grandchild) asArray
		equals: ((1 to: 9) collect: [ :i | grandCells at: i ]) asArray
]

{ #category : #tests }
ConformanceChildOutcomeTest >> testAnOuterAbortDiscardsNestedCollections [
	| memberCells grandCells outcome |
	"Nested parallel collections inside a transaction, the abort (§20.3 'Parent retry
	discards child outcomes', §20.8 'If failure escapes the parent, the parent aborts all its
	tentative contributions', §4.22.9 'descendant successes merged into a subsequently aborted
	child are also discarded'; ADR-020 H.6, D.4): the same nested collections, and then the outer
	block signals an Error: the abort discards every member's and every grandchild's write, the
	nested families' merged contributions included."
	memberCells := SharedStorage size: 3 initial: #untouched.
	grandCells := SharedStorage size: 9 initial: #untouched.
	outcome := [ Transaction atomic: [
			#(1 2 3) parallelCollect: [ :i |
				ConformanceChildOutcomeTest member: i cells: memberCells grandchildren: grandCells failing: #(2 3) ].
			Error signal: 'the outer transaction fails' ] ]
		on: Error
		do: [ :e | e return: e messageText ].
	self assert: 'the outer transaction fails' equals: outcome.
	self assert: ((1 to: 3) allSatisfy: [ :i | (memberCells at: i) == #untouched ]).
	self assert: ((1 to: 9) allSatisfy: [ :i | (grandCells at: i) == #untouched ])
]
