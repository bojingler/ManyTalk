"A block that another process reaches through storage (spec §6.8.11, §4.21.5, §4.21.9; ADR-018
A9.1): the runtime checks it when it is evaluated, before its body begins.

- F-34.3-518: without a mutable cell and without a non-local return it runs in the evaluating
  process, with that process's identity, dynamic bindings, handlers and authority.
- F-34.3-519: with a ^ in its code or in a block nested in it, it signals CannotReturn before its
  body begins, wherever the ^ lies; a mutable cell is OwnershipError first.
- F-34.3-521: another process reads and writes no mutable cell of it, by reflection either.
- F-34.3-522: it stays what it was at a boundary: no argument, capture or message; a safe callable is
  made from it by §6.9's validation, and never from another process's mutable cell. Nothing is made of
  one in the storage of a lease that the process has returned.

The blocks are those of a settled structured child, kept in its default storage and read by the
invoking execution after the join, and those of a lender, read by a borrower while the lender
lives. They are created by class-side methods, so that a child captures only the logs."
Class {
	#name : #ConformanceForeignBlockTest,
	#superclass : #ConformanceAllocationCase,
	#category : 'Conformance-Allocation'
}

{ #category : #blocks }
ConformanceForeignBlockTest class >> plainBlocksOver: aNumber binding: aBinding [
	"Blocks over immutable bindings and their own temporaries only."
	^ {
		[ :x | x + aNumber ].
		[ Processor activeProcess ].
		[ aBinding value ].
		[ Warning signal: 'asked' ].
		[ :node | node payload ] }
]

{ #category : #blocks }
ConformanceForeignBlockTest class >> returningBlocksIn: aLog [
	"Blocks with a ^: performed, on a path not taken, in a nested block never evaluated, and one
	that takes arguments. Each would write into aLog before it returned."
	^ {
		[ self logEntry: #performed in: aLog. ^ 1 ].
		[ self logEntry: #notTaken in: aLog. false ifTrue: [ ^ 2 ]. #ran ].
		[ self logEntry: #nested in: aLog. [ :x | ^ x ]. #ran ].
		[ :a :b | self logEntry: #arguments in: aLog. a > b ifTrue: [ ^ a ]. #ran ] }
]

{ #category : #blocks }
ConformanceForeignBlockTest class >> returningBlockOverACellIn: aLog [
	| var count |
	count := 0.
	^ [ count := count + 1. self logEntry: #cell in: aLog. ^ count ]
]

{ #category : #blocks }
ConformanceForeignBlockTest class >> counterIn: slots [
	"Evaluates in the lender: keeps a block over a mutable cell and the cell's activation in slots
	1 and 2, and answers a block that reads the cell."
	| var count |
	count := 5.
	slots at: 1 put: [ count := count + 1 ].
	slots at: 2 put: thisContext.
	^ [ count ]
]

{ #category : #blocks }
ConformanceForeignBlockTest class >> convertibleBlocksOver: aNumber [
	"One over an immutable value, one with a ^, one over a mutable cell, one over an Array of the
	creator's."
	| var cell own |
	cell := 1.
	own := Array new: 1.
	^ {
		[ :x | x + aNumber ].
		[ :x | x > 0 ifTrue: [ ^ x ]. aNumber ].
		[ :x | cell := cell + x ].
		[ :x | own at: 1 ] }
]

{ #category : #support }
ConformanceForeignBlockTest >> leftByAChild: aBlock [
	"What a structured child, settled before this answers, left in its default storage."
	^ TaskScope run: [ :scope |
		| child |
		child := scope fork: aBlock.
		scope join.
		child value ]
]

{ #category : #support }
ConformanceForeignBlockTest class >> outcomeOf: aBlock [
	"The value of aBlock, or the class name of the exception it signalled."
	^ [ aBlock value ] on: Error do: [ :e | e return: e class name asSymbol ]
]

{ #category : #tests }
ConformanceForeignBlockTest >> testAPlainBlockRunsAsTheEvaluatingProcesss [
	<conforms: 'F-34.3-518'>
	| blocks colour region node |
	colour := SharedRegion create allocateDuring: [ DynamicBinding default: #unbound ].
	blocks := self leftByAChild: [ colour value: #red during: [ ConformanceForeignBlockTest plainBlocksOver: 3 binding: colour ] ].
	self assert: 11 equals: ((blocks at: 1) value: 8).
	self assert: 11 equals: ((blocks at: 1) valueWithArguments: #(8)).
	self assert: (blocks at: 2) value == Processor activeProcess.
	self assert: #unbound equals: (blocks at: 3) value.
	self assert: #green equals: (colour value: #green during: [ (blocks at: 3) value ]).
	self assert: 'asked!' equals: ([ (blocks at: 4) value ] on: Warning do: [ :e | e resume: e messageText , '!' ]).
	region := OwnedRegion create.
	node := region allocateDuring: [ ConformanceGraphNode payload: #mine ].
	self assert: #mine equals: ((blocks at: 5) value: node)
]

{ #category : #tests }
ConformanceForeignBlockTest >> testABlockWithANonLocalReturnIsRefusedBeforeItsBody [
	<conforms: 'F-34.3-519'>
	| log blocks |
	log := self newLog.
	blocks := self leftByAChild: [ ConformanceForeignBlockTest returningBlocksIn: log ].
	self assert: #(#CannotReturn #CannotReturn #CannotReturn #CannotReturn) asArray
		equals: {
			self class outcomeOf: [ (blocks at: 1) value ].
			self class outcomeOf: [ (blocks at: 2) value ].
			self class outcomeOf: [ (blocks at: 3) value ].
			self class outcomeOf: [ (blocks at: 4) value: 2 value: 1 ] }.
	self assert: #CannotReturn equals: (self class outcomeOf: [ (blocks at: 4) valueWithArguments: #(1 2) ]).
	self assert: #CannotReturn equals: (self class outcomeOf: [ (blocks at: 2) on: ZeroDivide do: [ :e | e return: #handled ] ]).
	self assert: #CannotReturn equals: (self class outcomeOf: [ [ #body ] ensure: (blocks at: 2) ]).
	self assert: #CannotReturn equals: (self class outcomeOf: [ Transaction atomic: [ (blocks at: 2) value ] ]).
	self assert: #resumed equals: ([ (blocks at: 2) value ] on: CannotReturn do: [ :e | e return: #resumed ]).
	self assert: #() asArray equals: (self entriesOf: log)
]

{ #category : #tests }
ConformanceForeignBlockTest >> testAMutableCellIsRefusedFirst [
	"The table of §6.8.11: OwnershipError for the cell, also where the block has a ^."
	| log block |
	log := self newLog.
	block := self leftByAChild: [ { ConformanceForeignBlockTest returningBlockOverACellIn: log } ].
	self assert: #OwnershipError equals: (self class outcomeOf: [ block first value ]).
	self assert: #() asArray equals: (self entriesOf: log)
]

{ #category : #tests }
ConformanceForeignBlockTest >> testABorrowerEvaluatesTheLendersBlocks [
	"§6.8.11 ('a borrower that reads a block held in its borrowed footprint'): the same checks while
	the block's creator lives. The creator's own evaluation is not concerned."
	| region slots footprint log |
	log := self newLog.
	region := OwnedRegion create.
	slots := region allocateDuring: [ Array new: 2 ].
	slots at: 1 put: ((ConformanceForeignBlockTest plainBlocksOver: 3 binding: nil) at: 1).
	slots at: 2 put: ((ConformanceForeignBlockTest returningBlocksIn: log) at: 2).
	footprint := region registerRangeOf: slots from: 1 length: 2.
	TaskScope run: [ :scope |
		scope
			fork: [
				ConformanceAllocationCase logEntry: (ConformanceForeignBlockTest outcomeOf: [ (slots at: 1) value: 8 ]) in: log.
				ConformanceAllocationCase logEntry: (ConformanceForeignBlockTest outcomeOf: [ (slots at: 2) value ]) in: log ]
			under: (BorrowRequest readOnly: footprint).
		scope join ].
	self assert: #(11 #CannotReturn) asArray equals: (self entriesOf: log).
	self assert: #ran equals: (slots at: 2) value
]

{ #category : #holders }
ConformanceForeignBlockTest class >> evaluateAfterTheReturnOf: growth log: aLog [
	"A block a settled descendant left in growth's storage, evaluated before and after its return."
	| left block |
	left := growth allocateDuring: [
		TaskScope run: [ :scope |
			| child |
			child := scope fork: [ { [ self logEntry: #body in: aLog. #ran ] } ].
			scope join.
			child value ] ].
	block := left at: 1.
	self logEntry: (self outcomeOf: [ block value ]) in: aLog.
	growth return.
	self logEntry: (self outcomeOf: [ left at: 1 ]) in: aLog.
	self logEntry: (self outcomeOf: [ block value ]) in: aLog.
	^ #done
]

{ #category : #tests }
ConformanceForeignBlockTest >> testABlockInAReturnedLeasesStorageIsRefused [
	"§4.21.9 ('An access by the child fails with OwnershipError'), §6.8.11 ('only an execution that
	already holds authority over the storage containing it can evaluate it')."
	| region log |
	log := self newLog.
	region := OwnedRegion create.
	TaskScope run: [ :scope |
		scope
			fork: [ :authority | ConformanceForeignBlockTest evaluateAfterTheReturnOf: (authority allocationNamed: #growth) log: log ]
			under: (AllocationRequest into: region named: #growth).
		scope join ].
	self assert: #(#body #ran #OwnershipError #OwnershipError) asArray equals: (self entriesOf: log)
]

{ #category : #holders }
ConformanceForeignBlockTest class >> blocksAfter: aNumber [
	"A block without an argument and one with one, over an immutable binding."
	^ { [ aNumber ]. [ :x | x + aNumber ] }
]

{ #category : #holders }
ConformanceForeignBlockTest class >> outcomesOfMaking: block with: one [
	"What each construct answers that runs block, or one with an argument, by something made of it."
	^ {
		self outcomeOf: [ block asSafeCallable value ].
		self outcomeOf: [ (block asSafeCallableUnder: #()) value ].
		self outcomeOf: [ block future value ].
		self outcomeOf: [ (Task execute: block) value ].
		TaskScope run: [ :scope | self outcomeOf: [ | child |
			child := scope fork: block.
			scope join.
			child value ] ].
		self outcomeOf: [ (#(1 2) parallelCollect: one) last ].
		self outcomeOf: [ one asSafeCallable value: 2 ] }
]

{ #category : #holders }
ConformanceForeignBlockTest class >> makeAfterTheReturnOf: growth log: aLog [
	"What is made of a settled descendant's blocks before and after the return of growth, in whose
	storage they lie; last, a safe callable that was made before, and evaluated after."
	| left block one kept |
	left := growth allocateDuring: [
		TaskScope run: [ :scope |
			| child |
			child := scope fork: [ ConformanceForeignBlockTest blocksAfter: 5 ].
			scope join.
			child value ] ].
	block := left at: 1.
	one := left at: 2.
	kept := block asSafeCallable.
	(self outcomesOfMaking: block with: one) do: [ :each | self logEntry: each in: aLog ].
	growth return.
	(self outcomesOfMaking: block with: one) do: [ :each | self logEntry: each in: aLog ].
	self logEntry: kept value in: aLog.
	^ #done
]

{ #category : #tests }
ConformanceForeignBlockTest >> testNothingIsMadeOfABlockInAReturnedLeasesStorage [
	"§4.21.9 ('An access by the child fails with OwnershipError'), §6.8.11, §6.9: a safe callable, a
	future, a task, a fork and a callback read the block that they are made of. After the return of the
	lease they are refused as the block's evaluation is. A safe callable made before is the maker's own."
	| region log |
	log := self newLog.
	region := OwnedRegion create.
	TaskScope run: [ :scope |
		scope
			fork: [ :authority | ConformanceForeignBlockTest makeAfterTheReturnOf: (authority allocationNamed: #growth) log: log ]
			under: (AllocationRequest into: region named: #growth).
		scope join ].
	self assert: #(5 5 5 5 5 7 7) asArray equals: ((self entriesOf: log) copyFrom: 1 to: 7).
	self assert: (Array new: 7 withAll: #OwnershipError) equals: ((self entriesOf: log) copyFrom: 8 to: 14).
	self assert: 5 equals: (self entriesOf: log) last
]

{ #category : #tests }
ConformanceForeignBlockTest >> testAReflectiveAccessToAnothersCellIsRefused [
	<conforms: 'F-34.3-521'>
	"A borrower meets the lender's block and its activation while the lender lives: evaluating the
	block, reading the cell and writing it are refused, and the cell keeps its value."
	| region slots footprint log reader |
	log := self newLog.
	region := OwnedRegion create.
	slots := region allocateDuring: [ Array new: 2 ].
	reader := ConformanceForeignBlockTest counterIn: slots.
	footprint := region registerRangeOf: slots from: 1 length: 2.
	TaskScope run: [ :scope |
		scope
			fork: [ | cells |
				cells := slots at: 2.
				1 to: 4 do: [ :i |
					ConformanceAllocationCase logEntry: (ConformanceForeignBlockTest outcomeOf: [ cells tempAt: i ]) in: log.
					ConformanceAllocationCase logEntry: (ConformanceForeignBlockTest outcomeOf: [ cells tempAt: i put: 9 ]) in: log ].
				ConformanceAllocationCase logEntry: (ConformanceForeignBlockTest outcomeOf: [ (slots at: 1) value ]) in: log ]
			under: (BorrowRequest readOnly: footprint).
		scope join ].
	self assert: ((1 to: 9) collect: [ :i | #OwnershipError ]) asArray equals: (self entriesOf: log).
	self assert: 5 equals: reader value.
	self assert: 6 equals: (slots at: 1) value
]

{ #category : #tests }
ConformanceForeignBlockTest >> testAReachedBlockIsNoDataForABoundary [
	<conforms: 'F-34.3-522'>
	"Argument and message of an actor, capture of a future and of a structured child."
	| blocks plain reference refusals |
	blocks := self leftByAChild: [ ConformanceForeignBlockTest convertibleBlocksOver: 3 ].
	plain := blocks at: 1.
	reference := (Actor spawn: ConformanceGraphNode with: (ActorSpec named: 'block522')) reference.
	refusals := {
		self class outcomeOf: [ reference request: #payload: with: plain ].
		self class outcomeOf: [ reference send: #payload: with: { plain } ].
		self class outcomeOf: [ [ plain value: 1 ] future ].
		TaskScope run: [ :scope | self class outcomeOf: [ scope fork: [ plain value: 1 ] ] ] }.
	self assert: #(#BoundaryViolation #BoundaryViolation #BoundaryViolation #BoundaryViolation) asArray equals: refusals.
	self assert: 11 equals: (plain asSafeCallable value: 8).
	self assert: #InvalidCapture equals: (self class outcomeOf: [ (blocks at: 2) asSafeCallable ]).
	self assert: #InvalidCapture equals: (self class outcomeOf: [ (blocks at: 3) asSafeCallable ]).
	self assert: #InvalidCapture equals: (self class outcomeOf: [ (blocks at: 3) asSafeCallableUnder: #(cell) ]).
	self assert: #InvalidCapture equals: (self class outcomeOf: [ (blocks at: 4) asSafeCallable ])
]
