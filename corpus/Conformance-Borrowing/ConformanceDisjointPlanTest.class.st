"The disjoint-plan rows of §34.3 (spec §4.16.3–4.16.4; Companion §4.3–4.4; ADR-018 B.7, M.1):
a disjoint plan (BorrowRequest exclusiveEach:) over overlapping or repeated footprints is
refused before any callback or fork runs (F-34.3-023), and sequential lending (BorrowRequest
sequential:) grants one footprint to one invocation at a time in input order, each grant after
its predecessor's return (F-34.3-024). An empty footprint overlaps nothing (§4.13.4): it is lent
beside the object that holds its position (F-34.3-235), but not twice in one mutable partition
(F-34.3-236). Written by WS-D4 (round 1) as skeletons; both run since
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
	self assert: #() asArray equals: (self entriesOf: log).
	data at: 2 put: #owner.
	data at: 3 put: #owner.
	self assert: #owner equals: (data at: 2).
	#(1 3)
		parallelDo: [ :start | data at: start put: start. data at: start + 1 put: start ]
		under: (BorrowRequest exclusiveEach: { first. second }).
	self assert: #(1 1 3 3) asArray equals: data
]

{ #category : #tests }
ConformanceDisjointPlanTest >> testAnEmptyRangeIsLentBesideItsWholeObject [
	<conforms: 'F-34.3-235'>
	| region data whole empty log |
	"§34.3 'a zero-length range registered within an object: a disjoint-borrow plan that lends the
	whole object mutably to one child and the zero-length range to another being accepted, every
	access of the first child to the object succeeding, and the grant of the second child conferring
	access to no location' (§4.13.4 'Empty footprints', §4.16.3)."
	region := self newRegion.
	data := self arrayOf: 4 in: region.
	whole := region registerRangeOf: data from: 1 length: 4.
	empty := region registerRangeOf: data from: 3 length: 0.
	log := self newLog.
	#(1 2)
		parallelDo: [ :child |
			child = 1
				ifTrue: [ 1 to: 4 do: [ :slot | data at: slot put: slot. data at: slot put: (data at: slot) * 10 ] ]
				ifFalse: [
					2 to: 3 do: [ :slot |
						ConformanceBorrowCase
							logEntry: (ConformanceBorrowCase faultOf: [ data at: slot put: #stray ])
							in: log.
						ConformanceBorrowCase
							logEntry: (ConformanceBorrowCase faultOf: [ data at: slot ])
							in: log ] ] ]
		under: (BorrowRequest exclusiveEach: { whole. empty }).
	self
		assert: #(#OwnershipError #OwnershipError #OwnershipError #OwnershipError) asArray
		equals: (self entriesOf: log).
	self assert: #(10 20 30 40) asArray equals: data
]

{ #category : #tests }
ConformanceDisjointPlanTest >> testAnEmptyRangeIsNotLentTwiceInOnePartition [
	<conforms: 'F-34.3-236'>
	| region data empty other log before |
	"§34.3 'the same zero-length range named for two children of a mutable partition being rejected
	with InvalidFootprint before any callback begins, and two distinct zero-length ranges registered
	at one position being accepted for two children' (§4.13.4, §4.16.3)."
	region := self newRegion.
	data := self arrayOf: 4 in: region.
	empty := region registerRangeOf: data from: 3 length: 0.
	other := region registerRangeOf: data from: 3 length: 0.
	log := SharedStorage size: 2 initial: 0.
	before := self ledgerFootprint.
	self
		should: [
			#(1 2)
				parallelDo: [ :child | log at: child put: child ]
				under: (BorrowRequest exclusiveEach: { empty. empty }) ]
		raise: InvalidFootprint.
	self assert: before equals: self ledgerFootprint.
	self assert: 0 equals: (log at: 1) + (log at: 2).
	#(1 2)
		parallelDo: [ :child | log at: child put: child ]
		under: (BorrowRequest exclusiveEach: { empty. other }).
	self assert: 1 equals: (log at: 1).
	self assert: 2 equals: (log at: 2)
]

{ #category : #tests }
ConformanceDisjointPlanTest >> testALentEmptyRangeStaysValid [
	"§4.13.4: while an empty range is lent its registration stays valid, so a resize that would cut
	it off is refused; one that keeps its position runs, since the grant suspends no access."
	| region data empty |
	region := self newRegion.
	data := self arrayOf: 6 in: region.
	empty := region registerRangeOf: data from: 5 length: 0.
	TaskScope run: [ :scope |
		scope fork: [ Checkpoint await: #resized236 ] under: (BorrowRequest exclusive: empty).
		self should: [ data basicResize: 2 ] raise: BorrowConflict.
		self assert: 6 equals: data size.
		data at: 5 put: #owner.
		self assert: empty isValid.
		Checkpoint reach: #resized236.
		scope join ].
	data basicResize: 2.
	self deny: empty isValid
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
	self assert: #(#ok #ok #ok #ok) asArray equals: (self entriesOf: log).
	self assert: 10 equals: (account at: 2).
	self assert: 0 equals: (account at: 1).
	self assert: 4 equals: grants size.
	self assert: 4 equals: returns size.
	1 to: 3 do: [ :k | self assert: (returns at: k) < (grants at: k + 1) ].
	account at: 2 put: 0.
	self assert: 0 equals: (account at: 2)
]

{ #category : #tests }
ConformanceDisjointPlanTest >> testAPlanKeepsTheFootprintsItWasMadeWith [
	"§4.15.1, §4.16.3: exclusiveEach: takes a copy of the footprints. What the Array holds later, and what
	is stored into the Array that footprint answers, changes nothing in the request, and each child's lease names the footprint that it was lent, however late the
	child begins."
	| shared members footprints request kept named |
	shared := SharedRegion create.
	members := shared allocateDuring: [ (1 to: 40) collect: [ :i | Array with: i ] ].
	footprints := (members collect: [ :each | shared control registerRangeOf: each from: 1 length: 1 ]) asArray.
	kept := shared allocateDuring: [ footprints copy ].
	request := BorrowRequest exclusiveEach: kept.
	request footprint at: 1 put: 7.
	self assert: (request footprint at: 1) == (footprints at: 1).
	named := (1 to: 40)
		parallelCollect: [ :i :authority |
			i = 1 ifTrue: [ 1 to: 40 do: [ :k | kept at: k put: 7 ] ].
			authority leases first footprint ]
		under: request.
	self assert: 7 equals: (kept at: 40).
	1 to: 40 do: [ :i | self assert: (named at: i) == (footprints at: i) ]
]
