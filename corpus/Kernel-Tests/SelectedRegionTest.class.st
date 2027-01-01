"Allocation under a selected owned region that is sealed or was handed over (spec §4.12.2, §4.17;
ADR-018's notes of slice WS-RG): every allocation the program makes is refused before allocation,
with RegionSealed while a transfer unit seals the region and with OwnershipError once the region is
no longer the execution's, the selection stays in force, and an allocation succeeds again after the
owner's unseal. What is no member of a region is still made: values, blocks, handles and what a
future answers. So is an exception, which goes to the execution's working domain whatever is
selected (§4.14.5), so that the refusal itself can be signalled, reported and handled inside
allocateDuring:.

Before the slice an instantiation in a sealed region never ended, since its failure's own message
was instantiated there too, a copy was allocated in the sealed region, and after a hand-over every
allocation went into the new owner's region.

The tests make what they need in the region's block, their logs above all, before they select it.
A unit is out of its sender's hands when the send returns, in escrow or with the actor, so the
tests of a hand-over wait for no turn unless they say so.

The tests of reports hold that a handler's report runs under the program's selection while that
admits allocations, and in the default domain only where it refuses them.

The tests of nested selections leave an inner selection by every exit: its end, an exception and
retry, ^, and a cancellation.

The tests of a selection without an evaluation hold that select:during: leaves the domain as it was
where its block never runs: what stands in the block's place is none, the selection is refused, or a
cancellation arrives between the selection and the block."
Class {
	#name : #SelectedRegionTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #fixture }
SelectedRegionTest class >> outcomeOf: aBlock [
	"#made when aBlock completes, the class's name of the error it signals otherwise."
	^ [ aBlock value. #made ] on: Error do: [ :e | e return: e class name ]
]

{ #category : #fixture }
SelectedRegionTest class >> noBlocks [
	"What a program may write by mistake where a block belongs. All but nil and the number
	understand value."
	^ { nil. 3. 1 -> 2. DynamicBinding default: 5. [ 7 ] future. [ 7 ] asSafeCallable }
]

{ #category : #fixture }
SelectedRegionTest class >> refusalOf: aBlock [
	"The message that was not understood while aBlock was evaluated; nil if it ended."
	^ [ aBlock value. nil ] on: MessageNotUnderstood do: [ :e | e return: e message selector ]
]

{ #category : #fixture }
SelectedRegionTest class >> allocations [
	"Name and block of allocations the program makes, each into the selected region: instances,
	what the library makes in Smalltalk for its caller (a stream, the builder of a concatenation,
	the argument Array of send:with:), copies, a growing buffer, and an Array a primitive answers."
	| array list string stream method |
	array := Array with: 1 with: 2 with: 3.
	list := OrderedCollection withAll: array.
	string := 'abcdef'.
	stream := WriteStream on: String new.
	method := Object compiledMethodAt: #printString.
	^ {
		#new -> [ IdentityObject new ].
		#basicNew -> [ OrderedCollection basicNew ].
		#basicNewSize -> [ Array basicNew: 2 ].
		#emptyArray -> [ Array new: 0 ].
		#arrayWith -> [ Array with: 1 ].
		#brace -> [ { 1. 2. 3 } ].
		#collection -> [ OrderedCollection new ].
		#dictionary -> [ Dictionary new at: 1 put: 2; yourself ].
		#copyFromTo -> [ array copyFrom: 1 to: 2 ].
		#collect -> [ array collect: [ :each | each ] ].
		#shallowCopy -> [ array shallowCopy ].
		#copy -> [ list copy ].
		#deepCopy -> [ list deepCopy ].
		#asArray -> [ list asArray ].
		#stream -> [ ReadStream on: array ].
		#concatenation -> [ string , string ].
		#growth -> [ 100 timesRepeat: [ stream nextPutAll: string ] ].
		#printString -> [ 42 printString ].
		#literals -> [ method literals ].
		#sendWith -> [
			[ ActorTestRecorder retired send: #note: with: 1 ]
				on: ActorUnavailable
				do: [ :e | e return: 1 ] ] }
]

{ #category : #fixture }
SelectedRegionTest class >> runtimeAllocations [
	"Name and block of what is made although the selected region admits no allocation: values, whose
	construction storage goes to the default domain then, what the runtime makes for the
	execution, exceptions and their copies."
	| array float integer failing plan |
	array := Array with: 1 with: 2.
	float := 1.5.
	integer := SmallInteger maxVal.
	failing := [ 1 / 0 ] future.
	plan := AllocationRequest private.
	^ {
		#float -> [ float * 2.0 ].
		#largeInteger -> [ integer * integer ].
		#fraction -> [ 1 / 3 ].
		#association -> [ 1 -> 2 ].
		#string -> [ String new: 3 ].
		#block -> [ | var n | n := 1. [ n := n + 1 ] value ].
		#error -> [ Error new ].
		#errorWithText -> [ Error new messageText: 'text'; messageText ].
		#errorCopy -> [ Error new copy ].
		#errorShallowCopy -> [ Error new shallowCopy ].
		#handledError -> [ [ 1 / 0 ] on: ZeroDivide do: [ :e | e return: 1 ] ].
		#notUnderstood -> [ [ 1 foo ] on: MessageNotUnderstood do: [ :e | e return: 1 ] ].
		#future -> [ [ 1 ] future value ].
		#task -> [ (Task execute: [ 1 ]) value ].
		#failure -> [ [ failing value ] on: ZeroDivide do: [ :e | e return: 1 ] ].
		#outcome -> [ failing awaitOutcome isFailed ifFalse: [ Error signal ] ].
		#privateChildren -> [ array parallelDo: [ :each | Array new: each ] under: plan ] }
]

{ #category : #fixture }
SelectedRegionTest class >> startChild: anIndex in: aLog [
	"In a child: record the start in aLog, then allocate."
	aLog at: anIndex put: 1.
	^ Array new: anIndex
]

{ #category : #fixture }
SelectedRegionTest >> outcomesOf: associations into: anArray [
	"Evaluate each block of associations and keep its outcome in anArray, which no allocation
	domain matters to; answer whether the selection was the same after each."
	| domain |
	domain := AllocationDomain current.
	1 to: associations size do: [ :i |
		anArray at: i put: (self class outcomeOf: (associations at: i) value).
		AllocationDomain current == domain ifFalse: [ ^ false ] ].
	^ true
]

{ #category : #fixture }
SelectedRegionTest >> assert: outcomes of: associations are: aSymbol [
	"Every outcome is aSymbol; a failure names the allocation."
	associations with: outcomes do: [ :each :outcome |
		self assert: each key -> aSymbol equals: each key -> outcome ]
]

{ #category : #fixture }
SelectedRegionTest >> recorder: aLog [
	"The reference of an actor that records what it receives in aLog and unseals a unit it is sent."
	^ (Actor spawn: ActorTestRecorder with: (ActorSpec build: [ :spec |
		spec name: 'receiver'; arguments: aLog ])) reference
]

{ #category : #'tests - sealed' }
SelectedRegionTest >> testEveryAllocationIntoASealedRegionIsRefused [
	"§4.12.2: allocation into a sealed region is rejected before allocation; §4.17.3: after unseal
	the allocation authority is back. The selection is the same throughout."
	| region allocations sealed unsealed kept var unit |
	allocations := self class allocations.
	sealed := Array new: allocations size.
	unsealed := Array new: allocations size.
	kept := Array new: 2.
	region := OwnedRegion create.
	region allocateDuring: [
		unit := TransferUnit define: region.
		kept at: 1 put: (self outcomesOf: allocations into: sealed).
		unit unseal.
		kept at: 2 put: (self outcomesOf: allocations into: unsealed) ].
	self assert: sealed of: allocations are: #RegionSealed.
	self assert: unsealed of: self class allocations are: #made.
	self assert: #(true true) asArray equals: kept
]

{ #category : #'tests - sealed' }
SelectedRegionTest >> testWhatDoesNotBelongToTheRegionIsMadeWhileItIsSealed [
	"§4.12.2: the binding overrides no value-construction rule, and a completed value is no member
	of a region. What the runtime makes for the execution, and an exception while the region
	refuses, are in the process's default domain."
	| region allocations outcomes var kept |
	allocations := self class runtimeAllocations.
	outcomes := Array new: allocations size.
	region := OwnedRegion create.
	region allocateDuring: [
		TransferUnit define: region.
		kept := self outcomesOf: allocations into: outcomes ].
	self assert: outcomes of: allocations are: #made.
	self assert: kept
]

{ #category : #'tests - sealed' }
SelectedRegionTest >> testARefusalPassesAFailingConstructorAndItsHandler [
	"The refusal ends the constructor, runs its cleanups and reaches the handler, which allocates in
	the same domain and is refused as well; a handler that needs no allocation goes on."
	| region log answer |
	log := Array new: 4.
	region := OwnedRegion create.
	answer := region allocateDuring: [
		TransferUnit define: region.
		[ [ log at: 1 put: 1. OrderedCollection withAll: log. log at: 2 put: #late ]
			ensure: [ log at: 3 put: (self class outcomeOf: [ Array new: 1 ]) ] ]
			on: RegionSealed
			do: [ :e |
				log at: 4 put: (self class outcomeOf: [ e messageText , '!' ]).
				e return: e messageText ] ].
	self assert: #(1 nil #RegionSealed #RegionSealed) asArray equals: log.
	self assert: (answer includesSubstring: 'seals the selected region')
]

{ #category : #'tests - sealed' }
SelectedRegionTest >> testAnUnhandledRefusalFailsItsTask [
	"The refusal of a task that handles nothing is the task's failure (§9.3), with its text."
	| task failure |
	task := Task execute: [ | region |
		region := OwnedRegion create.
		region allocateDuring: [ TransferUnit define: region. Array new: 3 ] ].
	failure := task awaitOutcome.
	self assert: failure isFailed.
	self should: [ task value ] raise: RegionSealed
]

{ #category : #'tests - sealed' }
SelectedRegionTest >> testChildrenAreNotAcceptedIntoASealedRegion [
	"§4.3, §4.21.2: children allocate by default in the domain their invoker selected, so none is
	accepted while it admits no allocation; none has started."
	| region log outcomes array block var unit |
	log := SharedStorage size: 3 initial: 0.
	outcomes := Array new: 4.
	array := Array with: 1 with: 2.
	block := [ SelectedRegionTest startChild: 3 in: log ].
	region := OwnedRegion create.
	region allocateDuring: [
		unit := TransferUnit define: region.
		outcomes at: 1 put: (self class outcomeOf: [
			array parallelDo: [ :each | SelectedRegionTest startChild: each in: log ] ]).
		outcomes at: 2 put: (self class outcomeOf: [
			array parallelCollect: [ :each | SelectedRegionTest startChild: each in: log ] ]).
		TaskScope run: [ :scope |
			outcomes at: 3 put: (self class outcomeOf: [ scope fork: block ]) ].
		unit unseal.
		outcomes at: 4 put: (self class outcomeOf: [
			array parallelDo: [ :each | SelectedRegionTest startChild: each in: log ] ]) ].
	self assert: #(#RegionSealed #RegionSealed #RegionSealed #made) asArray equals: outcomes.
	self assert: 1 equals: (log at: 1).
	self assert: 1 equals: (log at: 2).
	self assert: 0 equals: (log at: 3)
]

{ #category : #'tests - sealed' }
SelectedRegionTest >> testACollectionsResultIsRefusedThoughItsChildrenAllocateElsewhere [
	"§4.21.2: private children may run while the selected region is sealed, or gone, since they
	allocate in regions of their own; parallelCollect: allocates its result where its invoker does
	(§4.12.2), so it is refused, before a child has started."
	| region log outcomes array plan receiver arguments slots var unit |
	log := SharedStorage size: 2 initial: 0.
	slots := SharedStorage size: 8 initial: 0.
	receiver := self recorder: slots.
	outcomes := Array new: 5.
	arguments := Array new: 1.
	array := Array with: 1 with: 2.
	plan := AllocationRequest private.
	region := OwnedRegion create.
	region allocateDuring: [ | root |
		root := Array with: #payload.
		unit := TransferUnit define: region.
		outcomes at: 1 put: (self class outcomeOf: [
			array parallelCollect: [ :each | SelectedRegionTest startChild: each in: log ] under: plan ]).
		outcomes at: 2 put: (log at: 1) + (log at: 2).
		unit unseal.
		outcomes at: 3 put: (self class outcomeOf: [
			array parallelCollect: [ :each | each ] under: plan ]).
		arguments at: 1 put: (TransferArgument root: root unit: (TransferUnit define: region)).
		receiver send: #receive: withArguments: arguments.
		outcomes at: 4 put: (self class outcomeOf: [
			array parallelCollect: [ :each | SelectedRegionTest startChild: each in: log ] under: plan ]).
		outcomes at: 5 put: (log at: 1) + (log at: 2) ].
	self assert: #(#RegionSealed 0 #made #OwnershipError 0) asArray equals: outcomes
]

{ #category : #'tests - sealed' }
SelectedRegionTest >> testATransactionIsRefusedInASealedRegion [
	"§4.12.2 Transactions: the binding and the allocations are transactional; the refusal is the
	transaction's failure, and the selection is in force after it."
	| region outcomes var unit |
	outcomes := Array new: 3.
	region := OwnedRegion create.
	region allocateDuring: [
		unit := TransferUnit define: region.
		outcomes at: 1 put: (self class outcomeOf: [ Transaction atomic: [ Array new: 1 ] ]).
		outcomes at: 2 put: AllocationDomain current == region control.
		unit unseal.
		outcomes at: 3 put: (self class outcomeOf: [ Transaction atomic: [ Array new: 1 ] ]) ].
	self assert: #(#RegionSealed true #made) asArray equals: outcomes
]

{ #category : #'tests - handed over' }
SelectedRegionTest >> testEveryAllocationIntoARegionHandedOverIsRefused [
	"§4.12.2: the caller must hold the region's allocation authority. From the accepted send on the
	region is not the sender's, whether the unit is in escrow, the actor's and sealed, or the
	actor's and unsealed: the outcomes are taken at once, and again after the turn has unsealed it."
	| region allocations runtime log receiver arguments atOnce later made kept |
	allocations := self class allocations.
	runtime := self class runtimeAllocations.
	atOnce := Array new: allocations size.
	later := Array new: allocations size.
	made := Array new: runtime size.
	kept := Array new: 3.
	arguments := Array new: 1.
	log := SharedStorage size: 8 initial: 0.
	receiver := self recorder: log.
	region := OwnedRegion create.
	region allocateDuring: [ | root |
		root := Array with: #payload.
		arguments at: 1 put: (TransferArgument root: root unit: (TransferUnit define: region)).
		receiver send: #receive: withArguments: arguments.
		kept at: 1 put: (self outcomesOf: allocations into: atOnce).
		[ (log at: 1) = 2 ] whileFalse: [ Processor yield ].
		kept at: 2 put: (self outcomesOf: allocations into: later).
		kept at: 3 put: (self outcomesOf: runtime into: made) ].
	self assert: atOnce of: allocations are: #OwnershipError.
	self assert: later of: allocations are: #OwnershipError.
	self assert: made of: runtime are: #made.
	self assert: #(true true true) asArray equals: kept.
	self assert: AllocationDomain current isNil
]

{ #category : #'tests - handed over' }
SelectedRegionTest >> testAUnitOverARegionHandedOverIsRefusedAsNotOwned [
	"§4.17.5: the region of a unit handed over is its new owner's, sealed or not, and define: says so.
	A region that its owner has sealed is RegionSealed (§4.17.1)."
	| region log receiver arguments outcomes |
	log := SharedStorage size: 8 initial: 0.
	receiver := self recorder: log.
	arguments := Array new: 1.
	outcomes := Array new: 3.
	region := OwnedRegion create.
	region allocateDuring: [ | root |
		root := Array with: #payload.
		arguments at: 1 put: (TransferArgument root: root unit: (TransferUnit define: region)) ].
	outcomes at: 1 put: (self class outcomeOf: [ TransferUnit define: region ]).
	receiver send: #receive: withArguments: arguments.
	outcomes at: 2 put: (self class outcomeOf: [ TransferUnit define: region ]).
	[ (log at: 1) = 2 ] whileFalse: [ Processor yield ].
	outcomes at: 3 put: (self class outcomeOf: [ TransferUnit define: region ]).
	self assert: #(#RegionSealed #OwnershipError #OwnershipError) asArray equals: outcomes
]

{ #category : #'tests - handed over' }
SelectedRegionTest >> testChildrenAreNotAcceptedIntoARegionHandedOver [
	"Children accepted under the sender's stale selection would allocate in the actor's region: none
	is accepted and none has started, before the turn unsealed the unit and after it. Nor has a
	transfer collection a place for its result there, with private children too (§11.9.9), and an
	empty input changes nothing (§11.2)."
	| region log started receiver arguments outcomes array block private |
	log := SharedStorage size: 8 initial: 0.
	started := SharedStorage size: 3 initial: 0.
	receiver := self recorder: log.
	arguments := Array new: 1.
	outcomes := Array new: 12.
	array := Array with: 1 with: 2.
	private := AllocationRequest private.
	block := [ SelectedRegionTest startChild: 3 in: started ].
	region := OwnedRegion create.
	region allocateDuring: [ | root |
		root := Array with: #payload.
		arguments at: 1 put: (TransferArgument root: root unit: (TransferUnit define: region)).
		receiver send: #receive: withArguments: arguments.
		#(0 6) do: [ :base |
			base = 6 ifTrue: [ [ (log at: 1) = 2 ] whileFalse: [ Processor yield ] ].
			outcomes at: base + 1 put: (self class outcomeOf: [
				array parallelDo: [ :each | SelectedRegionTest startChild: each in: started ] ]).
			outcomes at: base + 2 put: (self class outcomeOf: [
				array parallelCollect: [ :each | SelectedRegionTest startChild: each in: started ] ]).
			TaskScope run: [ :scope |
				outcomes at: base + 3 put: (self class outcomeOf: [ scope fork: block ]) ].
			outcomes at: base + 4 put: (self class outcomeOf: [
				array parallelCollectTransfer: [ :each | SelectedRegionTest startChild: each in: started ] under: private ]).
			outcomes at: base + 5 put: (self class outcomeOf: [
				#() parallelCollectTransfer: [ :each | each ] under: private ]).
			outcomes at: base + 6 put: (self class outcomeOf: [ #() parallelDo: [ :each | each ] ]) ] ].
	outcomes do: [ :each | self assert: #OwnershipError equals: each ].
	1 to: 3 do: [ :i | self assert: 0 equals: (started at: i) ]
]

{ #category : #'tests - handed over' }
SelectedRegionTest >> testAnExceptionIsNoMemberOfASelectedRegion [
	"§4.14.5: an exception and its copy are the process's own, made before the seal or after it: no
	root of the unit, and readable after the region went to the actor."
	| region log receiver arguments outcomes var before var copyBefore var after var copyAfter |
	log := SharedStorage size: 8 initial: 0.
	receiver := self recorder: log.
	arguments := Array new: 1.
	outcomes := Array new: 6.
	region := OwnedRegion create.
	region allocateDuring: [ | unit root |
		root := Array with: #payload.
		before := Error new messageText: 'before'; yourself.
		copyBefore := before copy.
		unit := TransferUnit define: region.
		after := Error new messageText: 'after'; yourself.
		copyAfter := before copy.
		outcomes at: 1 put: (self class outcomeOf: [ TransferResult root: before unit: unit ]).
		outcomes at: 2 put: (self class outcomeOf: [ TransferResult root: after unit: unit ]).
		arguments at: 1 put: (TransferArgument root: root unit: unit).
		receiver send: #receive: withArguments: arguments ].
	[ (log at: 1) = 2 ] whileFalse: [ Processor yield ].
	outcomes at: 3 put: (self class outcomeOf: [ before messageText ]).
	outcomes at: 4 put: (self class outcomeOf: [ copyBefore messageText ]).
	outcomes at: 5 put: after messageText.
	outcomes at: 6 put: copyAfter messageText.
	self
		assert: #(#BoundaryViolation #BoundaryViolation #made #made 'after' 'before') asArray
		equals: outcomes
]

{ #category : #'tests - reports' }
SelectedRegionTest >> testAWarningResumesInARegionThatRefuses [
	"Its default action writes its text, which allocates, with nothing selected."
	| region |
	region := OwnedRegion create.
	region allocateDuring: [ | unit |
		unit := TransferUnit define: region.
		self assert: (Warning signal: 'written from a sealed region') isNil.
		self assert: #RegionSealed equals: (self class outcomeOf: [ Array new: 1 ]).
		unit unseal ]
]

{ #category : #fixture }
SelectedRegionTest >> outcomeOfSendingAfter: aBlock [
	"Evaluate aBlock, with an object of a selected region that caches what it prints, under that
	region's selection; then send the region with that object as the root of its unit. #made when the
	unit is accepted, the name of the refusal otherwise; #notPrinted when aBlock printed nothing."
	| region log receiver arguments root outcome |
	log := SharedStorage size: 8 initial: 0.
	receiver := self recorder: log.
	arguments := Array new: 1.
	region := OwnedRegion create.
	root := region allocateDuring: [ | object | object := CachingPrintFixture new. aBlock value: object. object ].
	((root instVarAt: 1) isNil) ifTrue: [ ^ #notPrinted ].
	outcome := self class outcomeOf: [
		arguments at: 1 put: (TransferArgument root: root unit: (TransferUnit define: region)).
		receiver send: #receive: withArguments: arguments ].
	outcome = #made ifTrue: [ [ (log at: 1) = 2 ] whileFalse: [ Processor yield ] ].
	^ outcome
]

{ #category : #'tests - reports' }
SelectedRegionTest >> testAReportRunsUnderASelectionThatAdmitsAllocations [
	"§4.12.2: a report on a failure prints the program's objects, whose methods allocate in the region
	the program selected as they do elsewhere: the assertions' texts, and the text of a failing
	test's error. The region goes to an actor afterwards, with what they keep in it."
	#(#made #made #made #made)
		with: {
			[ :object | [ self assert: 3 equals: object ] on: TestFailure do: [ :e | e return: nil ] ].
			[ :object | [ self should: [ 3 ] raise: object ] on: TestFailure do: [ :e | e return: nil ] ].
			[ :object | [ self shouldnt: [ 1 / 0 ] raise: object ] on: TestFailure do: [ :e | e return: nil ] ].
			[ :object |
				TestResult new runCase: ((TestRunnerRegionFixture selector: #testSignalsTheErrorItWasGiven)
					signalling: (CachingTextErrorFixture new printed: object; yourself);
					yourself) ] }
		do: [ :expected :block | self assert: expected equals: (self outcomeOfSendingAfter: block) ]
]

{ #category : #'tests - reports' }
SelectedRegionTest >> testReportingLeavesTheSelectedDomainOnlyWhereItRefuses [
	"AllocationDomain reporting: answers its block's value, evaluated once, under the selection while
	that admits allocations (admitsAllocation), in the default domain while it refuses them, and the
	selection is in force after it. A shared region and a lease admit them."
	| region leased slots receiver arguments log shared var unit note |
	log := Array new: 15.
	slots := SharedStorage size: 8 initial: 0.
	receiver := self recorder: slots.
	arguments := Array new: 1.
	note := [ :index :control |
		log at: index put: AllocationDomain admitsAllocation.
		log at: index + 1 put: (AllocationDomain reporting: [ AllocationDomain current == control ]).
		log at: index + 2 put: (AllocationDomain reporting: [ AllocationDomain current isNil ]) ].
	note value: 1 value: nil.
	region := OwnedRegion create.
	region allocateDuring: [ | root |
		root := Array with: #payload.
		note value: 4 value: region control.
		unit := TransferUnit define: region.
		note value: 7 value: region control.
		self assert: AllocationDomain current == region control.
		unit unseal.
		note value: 10 value: region control.
		arguments at: 1 put: (TransferArgument root: root unit: (TransferUnit define: region)).
		receiver send: #receive: withArguments: arguments.
		note value: 13 value: region control ].
	[ (slots at: 1) = 2 ] whileFalse: [ Processor yield ].
	self
		assert: #(true true true true true false false false true true true false false false true) asArray
		equals: log.
	shared := SharedRegion create.
	self assert: (shared allocateDuring: [ AllocationDomain admitsAllocation ]).
	leased := OwnedRegion create.
	self assert: (TaskScope run: [ :scope |
		(scope
			fork: [ :authority |
				(authority allocationNamed: #lease) allocateDuring: [ AllocationDomain admitsAllocation ] ]
			under: (AllocationRequest into: leased named: #lease)) value ])
]

{ #category : #'tests - nested selections' }
SelectedRegionTest >> testASelectionComesBackWhenItsRegionWasSealedMeanwhile [
	"§4.12.2 Exit: every exit restores the previous domain. The outer region is sealed while the
	inner one is selected: it is selected again, refuses, and takes allocations after unseal."
	| outer inner outcomes var unit |
	outcomes := Array new: 5.
	outer := OwnedRegion create.
	inner := OwnedRegion create.
	outer allocateDuring: [
		outcomes at: 1 put: (self class outcomeOf: [
			inner allocateDuring: [ unit := TransferUnit define: outer. Array new: 1 ] ]).
		outcomes at: 2 put: AllocationDomain current == outer control.
		outcomes at: 3 put: (self class outcomeOf: [ Array new: 1 ]).
		outcomes at: 4 put: (self class outcomeOf: [
			AllocationDomain select: nil during: [ Array new: 1 ] ]).
		unit unseal.
		outcomes at: 5 put: (self class outcomeOf: [ Array new: 1 ]) ].
	self assert: #(#made true #RegionSealed #made #made) asArray equals: outcomes.
	self assert: AllocationDomain current isNil
]

{ #category : #'tests - nested selections' }
SelectedRegionTest >> testASelectionComesBackWhenItsRegionWasHandedOverMeanwhile [
	"The same when the outer region goes to an actor inside the inner selection: back in force, it
	admits nothing."
	| outer inner log receiver arguments outcomes |
	outcomes := Array new: 3.
	log := SharedStorage size: 8 initial: 0.
	receiver := self recorder: log.
	arguments := Array new: 1.
	outer := OwnedRegion create.
	inner := OwnedRegion create.
	outer allocateDuring: [ | root |
		root := Array with: #payload.
		outcomes at: 1 put: (self class outcomeOf: [
			inner allocateDuring: [
				arguments at: 1 put: (TransferArgument root: root unit: (TransferUnit define: outer)).
				receiver send: #receive: withArguments: arguments.
				Array new: 1 ] ]).
		outcomes at: 2 put: AllocationDomain current == outer control.
		outcomes at: 3 put: (self class outcomeOf: [ Array new: 1 ]) ].
	self assert: #(#made true #OwnershipError) asArray equals: outcomes.
	self assert: AllocationDomain current isNil
]

{ #category : #fixture }
SelectedRegionTest >> returnFrom: inner sealing: outer noting: anArray [
	"Leave the selection of inner, inside that of outer, by ^ from the innermost block, outer sealed
	there; note in anArray what an ensure: block between the two meets."
	outer allocateDuring: [
		[ inner allocateDuring: [ TransferUnit define: outer. ^ #returned ] ]
			ensure: [
				anArray at: 1 put: AllocationDomain current == outer control.
				anArray at: 2 put: (self class outcomeOf: [ Array new: 1 ]) ] ].
	^ #ended
]

{ #category : #'tests - nested selections' }
SelectedRegionTest >> testAReturnThroughNestedSelectionsRestoresEach [
	"§4.12.2 Exit: ^ through both selections gives the outer region back, sealed meanwhile, to the
	cleanup between them, and the default domain to the caller."
	| log |
	log := Array new: 2.
	self assert: #returned equals: (self returnFrom: OwnedRegion create sealing: OwnedRegion create noting: log).
	self assert: #(true #RegionSealed) asArray equals: log.
	self assert: AllocationDomain current isNil
]

{ #category : #'tests - nested selections' }
SelectedRegionTest >> testAnExceptionThroughANestedSelectionRestoresTheOuterOne [
	"A handler between the selections runs under the inner one, which is left when it returns or
	retries: the block evaluated again runs under the outer region, sealed meanwhile."
	| outer inner log |
	log := Array new: 4.
	outer := OwnedRegion create.
	inner := OwnedRegion create.
	outer allocateDuring: [ | var runs |
		runs := 0.
		[
			runs := runs + 1.
			runs = 1
				ifTrue: [ inner allocateDuring: [ TransferUnit define: outer. Error signal ] ]
				ifFalse: [
					log at: 2 put: AllocationDomain current == outer control.
					log at: 3 put: (self class outcomeOf: [ Array new: 1 ]) ] ]
			on: Error
			do: [ :e | log at: 1 put: AllocationDomain current == inner control. e retry ].
		log at: 4 put: runs ].
	self assert: #(true true #RegionSealed 2) asArray equals: log.
	self assert: AllocationDomain current isNil
]

{ #category : #'tests - nested selections' }
SelectedRegionTest >> testACancellationInANestedSelectionRestoresTheOuterOne [
	"§8.5: the cleanup between the selections runs under the outer region, sealed meanwhile, and is
	refused an allocation; the task ends cancelled. The task tells when it is inside both, and
	yields until the cancellation reaches it."
	| log task |
	log := SharedStorage size: 3 initial: 0.
	task := Task execute: [ | outer inner |
		outer := OwnedRegion create.
		inner := OwnedRegion create.
		outer allocateDuring: [
			[ inner allocateDuring: [
				TransferUnit define: outer.
				log at: 1 put: 1.
				[ true ] whileTrue: [ Processor yield ] ] ]
				ensure: [
					log at: 2 put: AllocationDomain current == outer control.
					log at: 3 put: (SelectedRegionTest outcomeOf: [ Array new: 1 ]) ] ] ].
	[ (log at: 1) = 1 ] whileFalse: [ Processor yield ].
	task cancel.
	self assert: task awaitOutcome isCancelled.
	self assert: (log at: 2).
	self assert: #RegionSealed equals: (log at: 3)
]

{ #category : #'tests - nested selections' }
SelectedRegionTest >> testRestoringSelectsNoRegionOfAnotherOwner [
	"privateRestore: takes a control without asking who holds its region, since each allocation asks:
	a control of a region that went to an actor gives its sender nothing."
	| region log receiver arguments outcomes |
	outcomes := Array new: 3.
	log := SharedStorage size: 8 initial: 0.
	receiver := self recorder: log.
	arguments := Array new: 1.
	region := OwnedRegion create.
	region allocateDuring: [ arguments at: 1 put: (Array with: #payload) ].
	arguments at: 1 put: (TransferArgument root: (arguments at: 1) unit: (TransferUnit define: region)).
	receiver send: #receive: withArguments: arguments.
	[ (log at: 1) = 2 ] whileFalse: [ Processor yield ].
	outcomes at: 1 put: (self class outcomeOf: [ region allocateDuring: [ Array new: 1 ] ]).
	[
		AllocationDomain privateRestore: region control.
		outcomes at: 2 put: (self class outcomeOf: [ Array new: 1 ]) ]
		ensure: [ AllocationDomain privateRestore: nil ].
	outcomes at: 3 put: (self class outcomeOf: [ AllocationDomain privateRestore: 3 ]).
	self assert: #(#OwnershipError #OwnershipError #OwnershipError) asArray equals: outcomes
]

{ #category : #'tests - no evaluation' }
SelectedRegionTest >> testWhatIsNoBlockLeavesNothingSelected [
	"§4.12.2 Exit: what is no block in the place of allocateDuring:'s block is refused, also if it
	understands value, and the domain is the previous one after it, for an owned region, a shared one
	and a lease. The owned region stayed selected before, so that later objects of the process were
	its members and its transfer unit refused each of them; the lease could not be returned."
	| leased |
	SelectedRegionTest noBlocks do: [ :noBlock |
		{ OwnedRegion create. SharedRegion create } do: [ :region |
			self assert: #ensure: equals: (SelectedRegionTest refusalOf: [ region allocateDuring: noBlock ]).
			self assert: AllocationDomain current isNil ] ].
	leased := OwnedRegion create.
	self assert: (TaskScope run: [ :scope |
		(scope
			fork: [ :authority | | lease refusals |
				lease := authority allocationNamed: #lease.
				refusals := SelectedRegionTest noBlocks collect: [ :noBlock |
					SelectedRegionTest refusalOf: [ lease allocateDuring: noBlock ] ].
				lease return.
				AllocationDomain current isNil and: [ refusals allSatisfy: [ :each | each == #ensure: ] ] ]
			under: (AllocationRequest into: leased named: #lease)) value ])
]

{ #category : #'tests - no evaluation' }
SelectedRegionTest >> testASelectionWithoutAnEvaluationGivesTheOuterOneBack [
	"Inside another selection the outer region is selected again: after nil in the block's place,
	after a refused selection, whose handler runs under the outer region too, and after a block."
	| outer inner log |
	log := Array new: 5.
	outer := OwnedRegion create.
	inner := OwnedRegion create.
	outer allocateDuring: [
		[ inner allocateDuring: nil ] on: MessageNotUnderstood do: [ :e | e return: nil ].
		log at: 1 put: AllocationDomain current == outer control.
		[ AllocationDomain select: 3 during: [ log at: 2 put: #evaluated ] ]
			on: OwnershipError
			do: [ :e | log at: 2 put: AllocationDomain current == outer control. e return: nil ].
		log at: 3 put: AllocationDomain current == outer control.
		inner allocateDuring: [ log at: 4 put: AllocationDomain current == inner control ].
		log at: 5 put: AllocationDomain current == outer control ].
	self assert: #(true true true true true) asArray equals: log.
	self assert: AllocationDomain current isNil
]

{ #category : #'tests - no evaluation' }
SelectedRegionTest >> testACancellationBetweenTheSelectionAndTheBlockRestoresTheOuterOne [
	"§4.12.2 Exit: a cancellation accepted when the inner region is selected and its block has not
	begun runs the cleanup further out under the outer region. SelectionCancelledFixture is
	AllocationDomain whose task asks for its own cancellation at that place. The task is spawned in
	a cleanup, so that a cancellation of the test does not leave it waiting (§8.4)."
	| log var task |
	log := SharedStorage size: 3 initial: nil.
	task := nil.
	[ [] ensure: [
		task := Task execute: [ | outer inner |
			CleanupCancellationTest startIn: log.
			outer := OwnedRegion create.
			inner := OwnedRegion create.
			outer allocateDuring: [
				[ SelectionCancelledFixture
					select: inner control
					cancelling: (log at: 1)
					during: [ log at: 2 put: #evaluated ] ]
					ensure: [ log at: 3 put: AllocationDomain current == outer control ] ] ] ].
	log at: 1 put: task cancellation.
	self assert: task awaitOutcome isCancelled ] ensure: [ task ifNotNil: [ task cancel ] ].
	self assert: (log at: 2) isNil.
	self assert: (log at: 3)
]
