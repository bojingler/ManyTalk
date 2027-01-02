"Direct shared allocation (spec §4.21.2, §4.14.5 'Structured children'; ADR-019 J.2): a structured child that is accepted while its invoker has a shared
region selected allocates in that region, as its invoker does, without a lease. F-34.3-524, F-34.3-544, F-34.3-545 and F-34.3-548 to F-34.3-550; F-34.3-538 is
ConformanceTransferCollectionTest's, and F-34.3-543 and F-34.3-546 are ConformanceDefaultAllocationTest's.

What the child runs on, its blocks, contexts and exceptions, goes to its own region all the same. An object tells by basicIsShared whether it lies in a
shared region, and by a registration in which."
Class {
	#name : #ConformanceDirectAllocationTest,
	#superclass : #ConformanceAllocationCase,
	#category : 'Conformance-Allocation'
}

{ #category : #children }
ConformanceDirectAllocationTest class >> childIn: aSharedRegion doing: aBlock [
	"What a child answers that is forked while aSharedRegion is selected, and that evaluates aBlock, which captures nothing of its maker's."
	^ aSharedRegion allocateDuring: [
		TaskScope run: [ :scope |
			| child |
			child := scope fork: aBlock.
			scope join.
			child value ] ]
]

{ #category : #children }
ConformanceDirectAllocationTest class >> failureOf: aBlock [
	"The class of the first failure of a child in the scope or the collection that aBlock runs, or of what it signals itself; else what it answers."
	^ aBlock
		on: StructuredFailure
		do: [ :failure | failure return: failure failures first className ]
]

{ #category : #assertions }
ConformanceDirectAllocationTest >> assert: aCollection liesIn: aSharedRegion [
	"A region registers only objects of its own."
	aCollection do: [ :each | self assert: each basicIsShared ].
	self assert: (aSharedRegion control registerSubregionContaining: aCollection) notNil
]

{ #category : #tests }
ConformanceDirectAllocationTest >> testABlockOfTheChildIsNoObjectOfTheRegion [
	<conforms: 'F-34.3-524'>
	"Neither as an element, nor as a result, from a fork and from a callback. A safe callable made of it is one."
	| region stored |
	region := SharedRegion create.
	stored := self class childIn: region doing: [
		| slots block |
		slots := Array new: 2.
		block := [ 3 ].
		{
			slots basicIsShared.
			ConformanceAllocationCase faultOf: [ slots at: 1 put: block ].
			ConformanceAllocationCase faultOf: [ slots at: 2 put: block asSafeCallable ].
			(slots at: 1) isNil.
			(slots at: 2) value } asReadOnlyCopy ].
	self assert: #(true #BoundaryViolation #ok true 3) equals: stored asLiteralArray.
	self assert: #BoundaryViolation equals: (self class failureOf: [ self class childIn: region doing: [ [ 3 ] ] ]).
	self
		assert: #BoundaryViolation
		equals: (self class failureOf: [ region allocateDuring: [ #(1) parallelCollect: [ :i | [ i ] ] ] ])
]

{ #category : #tests }
ConformanceDirectAllocationTest >> testAConstructorThatCollectsInParallel [
	<conforms: 'F-34.3-544'>
	| region built |
	region := SharedRegion create.
	built := region allocateDuring: [ ConformancePartsBuiltInParallel new ].
	self assert: { built. built parts. built others } , built parts asArray , built others asArray liesIn: region.
	{ built parts. built others } do: [ :collection |
		self assert: #(1 2 3) equals: (collection collect: [ :each | each at: 1 ]) asLiteralArray.
		self assert: 6 equals: ([ collection inject: 0 into: [ :sum :each | sum + (each at: 1) ] ] future value) ]
]

{ #category : #tests }
ConformanceDirectAllocationTest >> testOthersUseWhatAChildHasMadeBeforeItSettles [
	<conforms: 'F-34.3-545'>
	"The child puts its object into a cell and counts in it. So does a future, in turn with the child, each after it has read what the other one wrote."
	| region cell counted |
	region := SharedRegion create.
	cell := SharedStorage size: 1 initial: nil.
	counted := region allocateDuring: [
		TaskScope run: [ :scope |
			| child other |
			child := scope fork: [
				| made |
				made := Array with: 0 with: #child.
				cell at: 1 put: made.
				1 to: 99 by: 2 do: [ :n |
					[ (made at: 1) = (n - 1) ] whileFalse: [ Processor yield ].
					made at: 1 put: n ].
				[ (made at: 1) = 100 ] whileFalse: [ Processor yield ].
				made at: 2 ].
			other := [
				| made |
				[ (cell at: 1) isNil ] whileTrue: [ Processor yield ].
				made := cell at: 1.
				2 to: 98 by: 2 do: [ :n |
					[ (made at: 1) = (n - 1) ] whileFalse: [ Processor yield ].
					made at: 1 put: n ].
				[ (made at: 1) = 99 ] whileFalse: [ Processor yield ].
				made at: 2 put: #other; at: 1 put: 100.
				made at: 1 ] future.
			scope join.
			{ child value. other value } asReadOnlyCopy ] ].
	self assert: #(#other 100) equals: counted asLiteralArray.
	self assert: { cell at: 1 } liesIn: region
]

{ #category : #tests }
ConformanceDirectAllocationTest >> testCallbacksInATransaction [
	<conforms: 'F-34.3-548'>
	"What a callback has made goes with the callback's failure, and the rest is published as the transaction is. Until then nobody else sees it."
	| region cells seen |
	region := SharedRegion create.
	cells := SharedStorage size: 3 initial: nil.
	Transaction atomic: [
		region allocateDuring: [
			cells at: 3 put: (#(1 2) parallelCollect: [ :i |
				| made |
				made := Array with: i * 10.
				cells at: i put: made.
				made ]).
			Checkpoint reach: #made548.
			(cells at: 1) at: 1 put: 11 ] ].
	self assert: { cells at: 1. cells at: 2. cells at: 3 } liesIn: region.
	self assert: (cells at: 1) == ((cells at: 3) at: 1).
	self assert: #(11 20) equals: ([ ((cells at: 3) collect: [ :each | each at: 1 ]) asReadOnlyCopy ] future value) asLiteralArray.
	cells at: 1 put: nil; at: 2 put: nil; at: 3 put: nil.
	seen := Transaction atomic: [
		region allocateDuring: [
			| failed |
			failed := [
				#(1) parallelDo: [ :i |
					cells at: 1 put: (Array with: #discarded).
					Error signal: 'after the allocation' ].
				false ] on: CollectionFailure do: [ :failure | failure return: true ].
			#(2) parallelDo: [ :i | cells at: 2 put: (Array with: #kept) ].
			{ failed. (cells at: 1) isNil } asReadOnlyCopy ] ].
	self assert: #(true true) equals: seen asLiteralArray.
	self assert: (cells at: 1) isNil.
	self assert: #kept equals: ((cells at: 2) at: 1).
	self assert: #Error equals: ([
		Transaction atomic: [
			region allocateDuring: [
				#(3) parallelDo: [ :i | cells at: 3 put: (Array with: i) ].
				Error signal: 'the transaction' ] ] ] on: Error do: [ :e | e return: e class name asSymbol ]).
	self assert: (cells at: 3) isNil
]

{ #category : #children }
ConformanceDirectAllocationTest class >> leaseAndPlace [
	"Whether the process has a default lease, or what asking for it signals, and whether its objects lie in a shared region."
	^ {
		[ AllocationDomain defaultLease isDefault ] on: OwnershipError do: [ :e | e return: e class name asSymbol ].
		(Array new: 1) basicIsShared } asReadOnlyCopy
]

{ #category : #tests }
ConformanceDirectAllocationTest >> testTheChildsOwnChildrenFollowItsSelection [
	<conforms: 'F-34.3-549'>
	| seen |
	seen := self class childIn: SharedRegion create doing: [
		| own ask |
		own := OwnedRegion create.
		ask := [ TaskScope run: [ :scope |
			| child |
			child := scope fork: [ ConformanceDirectAllocationTest leaseAndPlace ].
			scope join.
			child value ] ].
		{ ask value. own allocateDuring: ask. ask value. #(1) parallelCollect: [ :i | ConformanceDirectAllocationTest leaseAndPlace ] } asReadOnlyCopy ].
	self assert: #(#OwnershipError true) equals: (seen at: 1) asLiteralArray.
	self assert: #(true false) equals: (seen at: 2) asLiteralArray.
	self assert: #(#OwnershipError true) equals: (seen at: 3) asLiteralArray.
	self assert: #(#OwnershipError true) equals: ((seen at: 4) at: 1) asLiteralArray
]

{ #category : #tests }
ConformanceDirectAllocationTest >> testNeitherKindOfChildHasADefaultLease [
	<conforms: 'F-34.3-550'>
	| region var seen |
	region := SharedRegion create.
	self assert: #(#OwnershipError true) equals: (self class childIn: region doing: [ ConformanceDirectAllocationTest leaseAndPlace ]) asLiteralArray.
	seen := region allocateDuring: [ #(1) parallelCollect: [ :i | ConformanceDirectAllocationTest leaseAndPlace ] under: AllocationRequest private ].
	self assert: #(#OwnershipError false) equals: (seen at: 1) asLiteralArray.
	seen := #(1) parallelCollect: [ :i | ConformanceDirectAllocationTest leaseAndPlace ] under: AllocationRequest private.
	self assert: #(#OwnershipError false) equals: (seen at: 1) asLiteralArray
]

{ #category : #tests }
ConformanceDirectAllocationTest >> testWhatTheChildRunsOnIsItsOwn [
	"§4.14.5 'Execution-bound objects', §4.3: blocks, exceptions and contexts go to the child's own region, as with a future that it starts everything does.
	AllocationDomain has the region as the default domain, and no capability for it, and the working domain beside it."
	| seen |
	seen := self class childIn: SharedRegion create doing: [
		| one |
		one := 1.
		{
			(Array new: 1) basicIsShared.
			[ one ] basicIsShared.
			Error new basicIsShared.
			([ 1 / 0 ] on: ZeroDivide do: [ :e | e return: e basicIsShared ]).
			[ (Array new: 1) basicIsShared ] future value.
			AllocationDomain current isNil.
			AllocationDomain isWorkingDomain.
			(AllocationDomain select: nil during: [ (Array new: 1) basicIsShared ]).
			(AllocationDomain workingDuring: [ (Array new: 1) basicIsShared or: [ AllocationDomain isWorkingDomain not ] ]).
			(Array new: 1) basicIsShared } asReadOnlyCopy ].
	self assert: #(true false false false false true false true false true) equals: seen asLiteralArray
]

{ #category : #tests }
ConformanceDirectAllocationTest >> testALentRegionRefusesTheChildAsItsInvoker [
	"§4.21.2: each allocation is judged as the invoker's would be at that moment. The fork isn't refused. A report goes to the working domain. Inside a
	waiting-access selection, with which the child begins, the allocation waits (§4.14.5)."
	| region flag holding seen cell |
	region := SharedRegion create.
	flag := self newFlag.
	holding := self newFlag.
	cell := SharedStorage size: 1 initial: nil.
	seen := TaskScope run: [ :scope |
		| told waiting |
		scope
			fork: [ holding at: 1 put: 1. [ (flag at: 1) = 0 ] whileTrue: [ Processor yield ] ]
			under: (BorrowRequest exclusive: region control wholeRegionFootprint).
		[ (holding at: 1) = 0 ] whileTrue: [ Processor yield ].
		told := [ ConformanceDirectAllocationTest childIn: region doing: [
			| refused admitted |
			"A set of exceptions, and the Array of the answer, would be allocated in the region themselves."
			refused := [ Array new: 1. #made ] on: AccessSuspended do: [ :e | e return: e class name asSymbol ].
			admitted := AllocationDomain admitsAllocation.
			AllocationDomain reporting: [ { refused. admitted. (Array new: 1) basicIsShared } asReadOnlyCopy ] ] ] future value.
		waiting := [ SharedRegion awaitAccessDuring: [
			ConformanceDirectAllocationTest childIn: region doing: [
				Processor activeProcess name: 'waits in the region'.
				cell at: 1 put: (Array new: 1).
				(cell at: 1) basicIsShared ] ] ] future.
		self waitUntil: [ self isProcessNamed: 'waits in the region' waitingOn: #access ].
		self assert: (cell at: 1) isNil.
		flag at: 1 put: 1.
		scope join.
		{ told. waiting value } asReadOnlyCopy ].
	self assert: #(#AccessSuspended false false) equals: (seen at: 1) asLiteralArray.
	self assert: (seen at: 2)
]

{ #category : #tests }
ConformanceDirectAllocationTest >> testAPlanOfTheChildAndAReduction [
	"A plan is made in the working domain: it may refer to what the region would not hold. The Array of part is no plan: in the region it couldn't
	hold what is the child's. And the callbacks of a reduction allocate in the region too."
	| region var sum |
	region := SharedRegion create.
	sum := self class childIn: region doing: [
		| own part answers |
		own := OwnedRegion create.
		part := own allocateDuring: [ Array with: 5 ].
		answers := #(1 2)
			parallelCollect: [ :i | i + (part at: 1) ]
			under: (BorrowRequest readOnly: (own allocateDuring: [ own registerSubregionContaining: { part } ])).
		answers inject: 0 into: [ :total :each | total + each ] ].
	self assert: 13 equals: sum.
	sum := region allocateDuring: [
		#(1 2 3 4)
			parallelReduceFixed: [ :a :b | Array with: (a isInteger ifTrue: [ a ] ifFalse: [ a at: 1 ]) + (b isInteger ifTrue: [ b ] ifFalse: [ b at: 1 ]) ]
			initial: 0 ].
	self assert: { sum } liesIn: region.
	self assert: 10 equals: (sum at: 1)
]

{ #category : #tests }
ConformanceDirectAllocationTest >> testWhatTheKernelMakesForTheChildLiesInItsWorkingDomain [
	"The region is lent as a whole. So everything that is still made in it is refused, and ends the child: a request, a plan and what belongs to one, the
	counts of an answer plan, the parts of a footprint, and what a Warning prints."
	| region flag holding log told |
	region := SharedRegion create.
	flag := self newFlag.
	holding := self newFlag.
	log := SharedStorage size: 9 initial: nil.
	told := TaskScope run: [ :scope |
		| child |
		scope
			fork: [ holding at: 1 put: 1. [ (flag at: 1) = 0 ] whileTrue: [ Processor yield ] ]
			under: (BorrowRequest exclusive: region control wholeRegionFootprint).
		[ (holding at: 1) = 0 ] whileTrue: [ Processor yield ].
		child := [ ConformanceDirectAllocationTest childIn: region doing: [
			| own members footprints footprint lendsEach union plan |
			own := OwnedRegion create.
			members := own allocateDuring: [ Array with: (Array with: 1) with: (Array with: 2) ].
			footprint := own allocateDuring: [ own registerSubregionContaining: { members at: 1 } ].
			footprints := own allocateDuring: [ Array with: footprint with: (own registerSubregionContaining: { members at: 2 }) ].
			log at: 1 put: (BorrowRequest readOnly: footprint) asCapturePlan isNil.
			lendsEach := BorrowRequest exclusiveEach: footprints.
			log at: 2 put: lendsEach footprint == lendsEach footprint.
			log at: 3 put: ((BorrowRequest readOnly: footprint) , (AllocationRequest into: own named: #growth)) isNil.
			log at: 4 put: (CapturePlan build: [ :plan | plan borrow: (BorrowRequest readOnly: footprint) ]) isNil.
			union := FootprintDescriptor unionOf: footprints.
			log at: 5 put: footprint parts size + union parts size.
			"The plan itself is an object of the program's."
			plan := AllocationDomain workingDuring: [ AnswerPlan on: Error choose: #skip with: #() ].
			log at: 6 put: (TaskScope
				run: [ :inner | [ Error signal ] withRestart: #skip offering: #() do: [ #skipped ] ]
				answering: plan).
			log at: 7 put: (Warning signal: 'printed by ConformanceDirectAllocationTest') isNil.
			log at: 8 put: ((AllocationRequest into: own named: #growth) asCapturePlan isNil or: [ CapturePlan supervised isNil ]).
			log at: 9 put: ([ Array new: 1. #made ] on: AccessSuspended do: [ :e | e return: #refused ]).
			#ended ] ] future awaitOutcome.
		flag at: 1 put: 1.
		scope join.
		child ].
	self assert: #(false false false false 3 #skipped true false #refused) asArray equals: ((1 to: 9) collect: [ :i | log at: i ]) asArray.
	self assert: told isCompleted
]

{ #category : #support }
ConformanceDirectAllocationTest class >> whatTheProcessKeeps [
	"What the kernel makes here that holds something of the process's own: the two ways to create an actor, whose handle has the control; a collection in
	its own order; streams that hold a block; an exception's tag, whose table this process may not have yet."
	| own argument first second lazy |
	first := Actor createWith: [ :x | OrderedCollection with: x ] asSafeCallable arguments: { 3 }.
	own := OwnedRegion create.
	argument := TransferArgument root: (own allocateDuring: [ OrderedCollection with: 4 with: 5 ]) unit: (TransferUnit define: own).
	second := Actor createFrom: argument.
	lazy := (ReadStream on: #(1 2 3 4)) reject: [ :each | each odd ].
	^ {
		(first reference request: #size) value.
		first control isNil.
		(second reference request: #size) value.
		#(3 1 2) asSortedCollection asArray asLiteralArray.
		(#(3 1 2) asSortedCollection add: 0; yourself) first.
		lazy upToEnd asArray asLiteralArray.
		((ReadStream on: #(1 2)) collect: [ :each | each * 2 ]) next.
		(Error new tag: 7; yourself) tag.
		(Error new messageText: 'without'; yourself) tag }
]

{ #category : #tests }
ConformanceDirectAllocationTest >> testWhatHoldsSomethingOfTheProcessIsMadeForIt [
	"In a child that allocates in the region, and for its invoker while it has selected one: nothing of it is refused, and above all nothing after an
	actor has come to exist and has got its unit. What is data lies in the region."
	| expected region told |
	expected := { 1. false. 2. #(1 2 3). 0. #(2 4). 2. 7. 'without' }.
	self assert: expected equals: self class whatTheProcessKeeps.
	region := SharedRegion create.
	told := self class childIn: region doing: [ ConformanceDirectAllocationTest whatTheProcessKeeps asReadOnlyCopy ].
	self assert: expected equals: told asArray.
	self assert: expected equals: (region allocateDuring: [ self class whatTheProcessKeeps ]) asArray.
	self assert: (region allocateDuring: [ #(3 1 2) asSortedCollection ]) basicIsShared.
	self deny: (region allocateDuring: [ (ReadStream on: #(1 2)) collect: [ :each | each ] ]) basicIsShared.
	self assert: (region allocateDuring: [ (ReadStream on: #(1 2)) collect: [ :each | each ] asSafeCallable ]) basicIsShared.
	"A process that has only asked for a tag there, before it had any, can give one afterwards."
	self assert: 5 equals: [
		SharedRegion create allocateDuring: [ Error new tag ].
		(Error new tag: 5; yourself) tag ] future value.
	"The table is there now, and takes the exceptions of the process with no region selected, and with another."
	self assert: 8 equals: (Error new tag: 8; yourself) tag.
	self assert: 9 equals: (SharedRegion create allocateDuring: [ (Error new tag: 9; yourself) tag ])
]

{ #category : #tests }
ConformanceDirectAllocationTest >> testTheChildPassesItsLeaseOn [
	"§4.22: a child that allocates in the region by default holds a lease of its invoker's own region besides, and passes it on. The request names the lease,
	which only its holder may use, so an object of the region couldn't hold it."
	| region destination made |
	region := SharedRegion create.
	destination := OwnedRegion create.
	made := region allocateDuring: [
		TaskScope run: [ :scope |
			| outer |
			outer := scope
				fork: [ :authority |
					| lease |
					lease := authority allocationNamed: #growth.
					TaskScope run: [ :innerScope |
						| child |
						child := innerScope
							fork: [ :inner |
								{
									(Array new: 1) basicIsShared.
									((inner allocationNamed: #inner) allocateDuring: [ Array new: 1 ]) basicIsShared } asReadOnlyCopy ]
							under: (AllocationRequest fromLease: lease named: #inner).
						innerScope join.
						child value ] ]
				under: (AllocationRequest into: destination named: #growth).
			scope join.
			outer value ] ].
	self assert: #(true false) equals: made asLiteralArray
]
