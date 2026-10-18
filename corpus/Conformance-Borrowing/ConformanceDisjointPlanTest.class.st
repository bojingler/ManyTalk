"The disjoint-plan rows of §34.3 (spec §4.16.3–4.16.4; Companion §4.3–4.4; ADR-018 B.7, M.1):
a disjoint plan (BorrowRequest exclusiveEach:) over overlapping or repeated footprints is
refused before any callback or fork runs (F-34.3-023), and sequential lending (BorrowRequest
sequential:) grants one footprint to one invocation at a time in input order, each grant after
its predecessor's return (F-34.3-024). Written by WS-D4 (round 1) as skeletons; both run since
WS-F3.6 (plans in collections and forkAll:, over WS-A6.4's disjoint plans and sequential
lending)."
Class {
	#name : #ConformanceDisjointPlanTest,
	#superclass : #ConformanceBorrowCase,
	#category : 'Conformance-Borrowing'
}

{ #category : #tests }
ConformanceDisjointPlanTest >> testOverlappingDisjointPlanIsRefusedBeforeAnyCallback [
	<conforms: 'F-34.3-023'>
	| region data first overlapping second log before |
	"§34.3 'disjoint-plan rejection before any callback executes' (§4.16.3: 'For mutable
	partitions, duplicate or overlapping footprints fail with InvalidFootprint'; Companion §4.3;
	ADR-018 B.3 step 1, B.7): exclusiveEach: over two registered ranges that overlap, or twice
	over one range, is refused with InvalidFootprint before any invocation begins, for
	parallelDo:under: and for forkAll:under: alike: the log stays empty, no lease, child or scope
	record is left, the scope stays open and the owner keeps writing the ranges. The same plan
	over disjoint ranges is accepted, and each invocation writes its own range."
	region := self newRegion.
	data := self arrayOf: 4 in: region.
	first := region registerRangeOf: data from: 1 length: 2.
	"Registration refuses a range overlapping a registered one (InvalidFootprint, §4.13), so the
	footprint overlapping first is the whole region's."
	overlapping := self wholeOf: region.
	second := region registerRangeOf: data from: 3 length: 2.
	log := self newLog.
	before := self ledgerFootprint.
	self
		should: [
			#(1 2)
				parallelDo: [ :slot | data at: slot put: #callback. ConformanceBorrowCase logEntry: slot in: log ]
				under: (BorrowRequest exclusiveEach: { first. overlapping }) ]
		raise: InvalidFootprint.
	self
		should: [
			#(1 2)
				parallelDo: [ :slot | data at: slot put: #callback. ConformanceBorrowCase logEntry: slot in: log ]
				under: (BorrowRequest exclusiveEach: { first. first }) ]
		raise: InvalidFootprint.
	TaskScope run: [ :scope |
		self
			should: [
				scope
					forkAll: {
						[ data at: 1 put: #fork. ConformanceBorrowCase logEntry: 1 in: log ].
						[ data at: 3 put: #fork. ConformanceBorrowCase logEntry: 3 in: log ] }
					under: (BorrowRequest exclusiveEach: { first. overlapping }) ]
			raise: InvalidFootprint.
		self assert: #open equals: scope state ].
	self assert: before equals: self ledgerFootprint.
	self assert: #() equals: (self entriesOf: log).
	data at: 2 put: #owner.
	data at: 3 put: #owner.
	self assert: #owner equals: (data at: 2).
	#(1 3)
		parallelDo: [ :start | data at: start put: start. data at: start + 1 put: start ]
		under: (BorrowRequest exclusiveEach: { first. second }).
	self assert: #(1 1 3 3) equals: data
]

{ #category : #tests }
ConformanceDisjointPlanTest >> testSequentialLendingNeverOverlapsItsGrants [
	<conforms: 'F-34.3-024'>
	| region account accountCells log trace grants returns |
	"§34.3 'sequential lending with no overlap between grants' (§4.16.4; Companion §4.4; §12.6;
	ADR-018 B.7, I): parallelDo:under: with BorrowRequest sequential: lends one footprint to the
	invocations one at a time. Every invocation finds the lent cells free of any other — the busy
	cell 0 —, marks them, yields and leaves them, all without a fault; every invocation passes
	#leaseGranted, and each grant follows its predecessor's #leaseReturned in the checkpoint trace
	(B.7: the next grant waits until the predecessor has settled and returned). The owner's own
	access is suspended for the operation and restored after it."
	region := self newRegion.
	account := region allocateDuring: [ Array with: 0 with: 0 ].
	accountCells := region registerRangeOf: account from: 1 length: 2.
	log := self newLog.
	#(1 2 3 4)
		parallelDo: [ :i |
			ConformanceBorrowCase
				logEntry: (ConformanceBorrowCase faultOf: [
					(account at: 1) = 0 ifFalse: [ ConformanceBorrowCase logEntry: #overlap in: log ].
					account at: 1 put: i.
					3 timesRepeat: [ Processor yield ].
					account at: 2 put: (account at: 2) + i.
					account at: 1 put: 0 ])
				in: log ]
		under: (BorrowRequest sequential: accountCells).
	trace := RuntimeDiagnostics checkpointTrace.
	grants := (1 to: trace size) select: [ :k | (trace at: k) == #leaseGranted ].
	returns := (1 to: trace size) select: [ :k | (trace at: k) == #leaseReturned ].
	self assert: #(#ok #ok #ok #ok) equals: (self entriesOf: log).
	self assert: 10 equals: (account at: 2).
	self assert: 0 equals: (account at: 1).
	self assert: 4 equals: grants size.
	self assert: 4 equals: returns size.
	1 to: 3 do: [ :k | self assert: (returns at: k) < (grants at: k + 1) ].
	account at: 2 put: 0.
	self assert: 0 equals: (account at: 2)
]
