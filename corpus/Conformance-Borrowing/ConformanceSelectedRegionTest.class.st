"The rows of §34.3 on a region an execution has selected as its allocation domain (spec §4.12.2,
§4.14.5, §4.17.1; ADR-018 C.2, C.3 and their amendment for lent regions): what the region is sealed,
transferred or lent does to an ordinary allocation, and that the blocks, variables and exceptions
of the execution are never its members.

- F-34.3-255 to F-34.3-257: a sealed region refuses with RegionSealed, until the unit is dissolved.
- F-34.3-258: a transferred region refuses with OwnershipError.
- F-34.3-259: under nested selections an execution-bound object belongs to neither region.
- F-34.3-260 to F-34.3-262: a block with a mutable variable, stored in the region or not, before a
  transfer and before a borrow.
- F-34.3-267 in part, without the ID: a block, a context or an exception that a settled child left in
  a region and the root reaches keeps the region from a transfer (§4.17.4).
- F-34.3-263 to F-34.3-266: a region lent as a whole refuses with AccessSuspended, an owned region
  its owner, a shared one everybody but the holder of an exclusive borrow; a read-only borrow
  excludes its holder too.
- F-34.3-459, F-34.3-523, F-34.3-525 to F-34.3-530: under a selected shared region a value, a block
  and an exception hold private references, the region's objects refuse all three, and what the
  constructor of an exception allocates besides it is an object of the region.

Membership is read through the registration of a subregion, which only direct members enter
(InvalidFootprint otherwise, §4.13.2), and through the root of a unit (§4.18.2). An outcome is noted
in an Array or a log made before the selection, since a report made under it would be refused as
well."
Class {
	#name : #ConformanceSelectedRegionTest,
	#superclass : #ConformanceBorrowCase,
	#category : 'Conformance-Borrowing'
}

{ #category : #outcomes }
ConformanceSelectedRegionTest class >> outcomeOf: aBlock [
	"#made when aBlock completes, the name of the class of the error it signals otherwise."
	^ [ aBlock value. #made ] on: Error do: [ :e | e return: e class name ]
]

{ #category : #outcomes }
ConformanceSelectedRegionTest >> outcomeOf: aBlock [
	^ self class outcomeOf: aBlock
]

{ #category : #outcomes }
ConformanceSelectedRegionTest >> is: anObject aMemberOf: aRegion [
	"Whether anObject is a direct member of aRegion, which is neither sealed nor lent."
	^ [ aRegion registerSubregionContaining: (Array with: anObject). true ]
		on: InvalidFootprint
		do: [ :e | e return: false ]
]

{ #category : #'tests - sealed' }
ConformanceSelectedRegionTest >> testASealedSelectedRegionRefusesOrdinaryAllocations [
	<conforms: 'F-34.3-255'>
	| region var unit var member var before var after var refusal var count |
	"§34.3 'a region sealed while its owner has it selected: an ordinary allocation under the binding
	signaling RegionSealed, the exception being delivered to a handler, and neither that exception
	nor a block created before or after the sealing being a member of the unit' (§4.17.1)."
	region := self newRegion.
	count := 0.
	region allocateDuring: [
		member := Array with: 1.
		before := [ count := count + 1 ].
		unit := TransferUnit define: region.
		after := [ count := count + 10 ].
		refusal := [ Array new: 1. nil ] on: RegionSealed do: [ :e | e return: e ].
		before value.
		after value ].
	self assert: RegionSealed equals: refusal class.
	self assert: 11 equals: count.
	{ refusal. before. after } do: [ :each |
		self should: [ TransferResult root: each unit: unit ] raise: BoundaryViolation ].
	self assert: member == (TransferResult root: member unit: unit) root.
	unit unseal.
	{ refusal. before. after } do: [ :each | self deny: (self is: each aMemberOf: region) ].
	self assert: (self is: member aMemberOf: region)
]

{ #category : #'tests - sealed' }
ConformanceSelectedRegionTest >> testFailuresAreReportedByTheirOwnExceptionsInASealedRegion [
	<conforms: 'F-34.3-256'>
	| region outcomes var constructed var unit |
	"§34.3 'in the same binding, a failed primitive and a message that is not understood being
	reported by their ordinary exceptions after the sealing, and an exception that application code
	constructs being allocated in the working domain and signaled, while an object that its
	initializer allocates besides it signals RegionSealed' (§4.14.5, §4.17.1)."
	region := self newRegion.
	outcomes := Array new: 6.
	region allocateDuring: [ | member |
		member := Array with: 1.
		unit := TransferUnit define: region.
		outcomes at: 1 put: (self outcomeOf: [ 1 / 0 ]).
		outcomes at: 2 put: (self outcomeOf: [ member at: 2 ]).
		outcomes at: 3 put: (self outcomeOf: [ member at: 2 put: 1 ]).
		outcomes at: 4 put: (self outcomeOf: [ member noSuchMessage: 1 ]).
		constructed := Error new messageText: 'constructed'; yourself.
		outcomes at: 5 put: ([ constructed signal ] on: Error do: [ :e | e return: e == constructed ]).
		outcomes at: 6 put: (self outcomeOf: [ ConformanceNotingFailure about: member ]) ].
	self
		assert: #(#ZeroDivide #SubscriptOutOfBounds #SubscriptOutOfBounds #MessageNotUnderstood true #RegionSealed) asArray
		equals: outcomes.
	unit unseal.
	self deny: (self is: constructed aMemberOf: region)
]

{ #category : #'tests - sealed' }
ConformanceSelectedRegionTest >> testAllocationSucceedsAgainOnceTheUnitIsDissolved [
	<conforms: 'F-34.3-257'>
	| region outcomes var made var block var count |
	"§34.3 'the unit being dissolved inside the binding: ordinary allocation succeeding again, and a
	block created afterwards being allocated in the working domain and not in the region' (§4.17.3).
	A binding made while the region is sealed is no different: it needs the allocation authority,
	which the owner has (§4.12.2)."
	region := self newRegion.
	outcomes := Array new: 3.
	count := 0.
	region allocateDuring: [ | unit |
		unit := TransferUnit define: region.
		outcomes at: 1 put: (self outcomeOf: [ Array new: 1 ]).
		region allocateDuring: [
			outcomes at: 2 put: (self outcomeOf: [ Array new: 1 ]).
			unit unseal.
			outcomes at: 3 put: (self outcomeOf: [ Array new: 1 ]) ].
		made := Array new: 1.
		block := [ count := count + 1 ] ].
	block value.
	self assert: #(#RegionSealed #RegionSealed #made) asArray equals: outcomes.
	self assert: 1 equals: count.
	self assert: (self is: made aMemberOf: region).
	self deny: (self is: block aMemberOf: region)
]

{ #category : #'tests - transferred' }
ConformanceSelectedRegionTest >> testATransferredSelectedRegionRefusesItsPreviousOwner [
	<conforms: 'F-34.3-258'>
	| region control arguments outcomes var count var inEscrow var afterwards |
	"§34.3 'a region transferred while its previous owner has it selected: an ordinary allocation
	under the binding signaling OwnershipError, and a block created afterwards being allocated in
	the previous owner's working domain, also after the new owner has dissolved the unit' (§4.17.5).
	A block in the actor's region would be out of the sender's reach, with its variable."
	region := self newRegion.
	control := Actor spawn: ConformanceRegionReceiver with: (ActorSpec named: 'receiver258').
	arguments := Array new: 1.
	outcomes := Array new: 4.
	count := 0.
	region allocateDuring: [
		arguments at: 1 put: (TransferArgument root: (Array with: 1) unit: (TransferUnit define: region)).
		control reference send: #dissolve: withArguments: arguments.
		outcomes at: 1 put: (self outcomeOf: [ Array new: 1 ]).
		inEscrow := [ count := count + 1 ].
		outcomes at: 2 put: (self outcomeOf: inEscrow).
		Checkpoint await: #dissolved258.
		outcomes at: 3 put: (self outcomeOf: [ Array new: 1 ]).
		afterwards := [ count := count + 10 ].
		outcomes at: 4 put: (self outcomeOf: afterwards) ].
	inEscrow value.
	afterwards value.
	control close.
	self assert: #(#OwnershipError #made #OwnershipError #made) asArray equals: outcomes.
	self assert: 22 equals: count
]

{ #category : #'tests - nested' }
ConformanceSelectedRegionTest >> testUnderNestedSelectionsABlockAndAnExceptionBelongToNeitherRegion [
	<conforms: 'F-34.3-259'>
	| outer inner var openBlock var openException var sealedBlock var sealedException var count var unit |
	"§34.3 'a region selected inside the binding of another region that its owner owns, sealed or
	not: execution-bound objects being allocated in the working domain of the process and in neither
	region' (§4.12.2, §4.14.5)."
	outer := self newRegion.
	inner := self newRegion.
	count := 0.
	outer allocateDuring: [
		inner allocateDuring: [
			openBlock := [ count := count + 1 ].
			openException := Error new ].
		unit := TransferUnit define: inner.
		inner allocateDuring: [
			sealedBlock := [ count := count + 10 ].
			sealedException := Error new ] ].
	unit unseal.
	openBlock value.
	sealedBlock value.
	self assert: 11 equals: count.
	{ openBlock. openException. sealedBlock. sealedException } do: [ :each |
		self deny: (self is: each aMemberOf: outer).
		self deny: (self is: each aMemberOf: inner) ]
]

{ #category : #'tests - blocks' }
ConformanceSelectedRegionTest >> testABlockStoredInTheRegionKeepsItFromATransfer [
	<conforms: 'F-34.3-260'>
	| region control root var unit var counter block |
	"§34.3 'a block that captures a mutable local, created while an explicitly created owned region
	is selected and stored in an object of the region: the block and the cell not being members of
	the region, a transfer of the region as an input being rejected with BoundaryViolation, the unit
	staying with its owner, and a later assignment to the local succeeding' (§4.17.1, §4.17.4)."
	region := self newRegion.
	control := Actor spawn: ConformanceRegionReceiver with: (ActorSpec named: 'receiver260').
	counter := 0.
	root := region allocateDuring: [ Array with: [ counter := counter + 1 ] ].
	block := root at: 1.
	self deny: (self is: block aMemberOf: region).
	unit := TransferUnit define: region.
	self
		should: [ control reference send: #dissolve: with: (TransferArgument root: root unit: unit) ]
		raise: BoundaryViolation.
	control close.
	self assert: region isSealed.
	unit unseal.
	block value.
	counter := counter + 1.
	self assert: 2 equals: counter.
	self assert: (root at: 1) == block
]

{ #category : #'tests - what a child left' }
ConformanceSelectedRegionTest class >> leave: aSymbol in: region [
	"region, the sender's, sealed, as a TransferArgument. Its root is an Array that a settled child
	allocated there under its default allocation lease, with a block, a context or an exception of
	that child in it."
	| root |
	root := region allocateDuring: [
		TaskScope run: [ :scope |
			| child |
			child := scope fork: [
				| left |
				left := Array new: 1.
				aSymbol == #block ifTrue: [ left at: 1 put: [ 3 ] ].
				aSymbol == #context ifTrue: [ left at: 1 put: thisContext ].
				aSymbol == #exception ifTrue: [ left at: 1 put: Error new ].
				aSymbol == #handled ifTrue: [ left at: 1 put: ([ Error signal: 'left' ] on: Error do: [ :e | e return: e ]) ].
				left ].
			scope join.
			child value ] ].
	^ TransferArgument root: root unit: (TransferUnit define: region)
]

{ #category : #'tests - what a child left' }
ConformanceSelectedRegionTest >> testWhatAChildLeftOfItsOwnKeepsTheRegionFromATransfer [
	"The part of F-34.3-267 that the result root reaches, without the ID: §34.3 'a region holding a
	reachable ordinary block, reified context, or exception that a settled structured child allocated
	under a default allocation lease into it: its transfer as a result and as an input being rejected
	with BoundaryViolation before any ownership changes' (§4.17.4 'Members that cannot change owner').
	As an input nothing has moved: the unit is sealed, the sender reads the root, dissolves the unit
	and transfers the region once the object is out of it. The other parts of the row, an object that
	a variable alone holds and one that nothing holds, are in ConformanceTransferUnitTest."
	#(#block #context #exception #handled) do: [ :kind |
		| control region envelope endpoint producer |
		region := self newRegion.
		control := Actor spawn: ConformanceRegionReceiver with: (ActorSpec named: 'receiver267').
		envelope := ConformanceSelectedRegionTest leave: kind in: region.
		self assert: kind -> #BoundaryViolation equals: kind -> (self outcomeOf: [ control reference send: #dissolve: with: envelope ]) asSymbol.
		self assert: envelope unit isSealed.
		self assert: (envelope root at: 1) notNil.
		envelope unit unseal.
		envelope root at: 1 put: nil.
		self assert: #made equals: (self outcomeOf: [
			control reference send: #dissolve: with: (TransferArgument root: envelope root unit: (TransferUnit define: region)) ]) asSymbol.
		control close.
		endpoint := TransferReceiver new.
		producer := Task execute: [ ConformanceSelectedRegionTest leave: kind in: OwnedRegion create ] transferTo: endpoint.
		self assert: kind -> #BoundaryViolation equals: kind -> (self outcomeOf: [ producer observation value ]) asSymbol.
		self assert: kind -> #BoundaryViolation equals: kind -> (self outcomeOf: [ endpoint claim ]) asSymbol ]
]

{ #category : #'tests - blocks' }
ConformanceSelectedRegionTest >> testAVariableStaysWithItsBlocksCreatorWhenTheRegionGoes [
	<conforms: 'F-34.3-261'>
	| region control arguments var counter var block var accepted |
	"§34.3 'the same body without the store: the transfer from inside the binding being accepted, and
	the sender's later assignment to the captured local succeeding' (§4.17.1)."
	region := self newRegion.
	control := Actor spawn: ConformanceRegionReceiver with: (ActorSpec named: 'receiver261').
	arguments := Array new: 1.
	counter := 0.
	region allocateDuring: [
		block := [ counter := counter + 1 ].
		arguments at: 1 put: (TransferArgument root: (Array with: 1) unit: (TransferUnit define: region)).
		accepted := self outcomeOf: [ control reference send: #dissolve: withArguments: arguments ].
		counter := counter + 1.
		block value ].
	block value.
	control close.
	self assert: #made equals: accepted.
	self assert: 3 equals: counter
]

{ #category : #'tests - blocks' }
ConformanceSelectedRegionTest >> testAnExclusiveBorrowLeavesTheOwnersVariablesAlone [
	<conforms: 'F-34.3-262'>
	| region data var counter var block |
	"§34.3 'an exclusive borrow of an explicitly created region that was selected when its owner
	created a block capturing a mutable local: the owner's assignment to that local during the
	borrow succeeding' (§4.14.5, §4.15.4). The region's own Array is out of the owner's reach."
	region := self newRegion.
	counter := 0.
	data := region allocateDuring: [ block := [ counter := counter + 1 ]. Array new: 1 ].
	TaskScope run: [ :scope |
		scope
			fork: [ Checkpoint await: #assigned262 ]
			under: (BorrowRequest exclusive: (self wholeOf: region)).
		self assert: #AccessSuspended equals: (self outcomeOf: [ data at: 1 put: 1 ]).
		counter := counter + 1.
		block value.
		Checkpoint reach: #assigned262.
		scope join ].
	self assert: 2 equals: counter
]

{ #category : #'tests - lent' }
ConformanceSelectedRegionTest >> testAnOwnedRegionLentExclusivelyRefusesItsOwner [
	<conforms: 'F-34.3-263'>
	| region outcomes var refusal var block var count var made |
	"§34.3 'a region lent whole and exclusively to a child of a task scope while its owner has it
	selected: the owner's ordinary allocation under the binding signaling AccessSuspended before
	allocation, the exception being delivered to a handler, a block that the owner creates during
	the borrow being evaluated, neither being a member of the region, and allocation under the
	binding succeeding after the child has settled' (§4.12.2). A borrow of a range of the region
	refuses nothing: it protects its own footprint alone (§4.13.4)."
	region := self newRegion.
	outcomes := Array new: 4.
	count := 0.
	TaskScope run: [ :scope | | whole range child ranged |
		whole := self wholeOf: region.
		range := region registerRangeOf: (self arrayOf: 2 in: region) from: 1 length: 2.
		child := scope fork: [ Checkpoint await: #refused263 ] under: (BorrowRequest exclusive: whole).
		region allocateDuring: [
			outcomes at: 1 put: AllocationDomain admitsAllocation.
			refusal := [ Array new: 1. nil ] on: AccessSuspended do: [ :e | e return: e ].
			block := [ count := count + 1 ].
			block value.
			outcomes at: 2 put: (self outcomeOf: [ outcomes copy ]).
			Checkpoint reach: #refused263.
			child value.
			made := Array new: 1.
			outcomes at: 3 put: AllocationDomain admitsAllocation ].
		ranged := scope fork: [ Checkpoint await: #allocated263 ] under: (BorrowRequest exclusive: range).
		region allocateDuring: [ outcomes at: 4 put: (self outcomeOf: [ Array new: 1 ]) ].
		Checkpoint reach: #allocated263.
		ranged value ].
	self assert: #(false #AccessSuspended true #made) asArray equals: outcomes.
	self assert: AccessSuspended equals: refusal class.
	self assert: 1 equals: count.
	self deny: (self is: refusal aMemberOf: region).
	self deny: (self is: block aMemberOf: region).
	self assert: (self is: made aMemberOf: region)
]

{ #category : #'tests - lent' }
ConformanceSelectedRegionTest >> testASharedRegionLentExclusivelyRefusesEveryOtherExecution [
	<conforms: 'F-34.3-264'>
	| shared control log |
	"§34.3 'a shared region lent whole and exclusively to a child while another process, which
	received the region in a message, has it selected: that process's ordinary allocation signaling
	AccessSuspended before allocation, as an allocation by the creator of the region does, and
	allocation under the binding succeeding after the borrow has returned' (§4.12.2)."
	shared := SharedRegion create.
	control := Actor spawn: ConformanceRegionReceiver with: (ActorSpec named: 'receiver264').
	log := self newLog.
	control reference send: #allocateIn:log: with: shared with: log.
	Checkpoint await: #selected264.
	TaskScope run: [ :scope |
		scope
			fork: [ Checkpoint await: #creatorRefused264 ]
			under: (BorrowRequest exclusive: shared control wholeRegionFootprint).
		Checkpoint reach: #lent264.
		Checkpoint await: #refused264.
		shared allocateDuring: [
			ConformanceBorrowCase logEntry: (self outcomeOf: [ Array new: 1 ]) in: log ].
		Checkpoint reach: #creatorRefused264.
		scope join ].
	Checkpoint reach: #returned264.
	(control reference request: #yourself) value.
	control close.
	self assert: #(#AccessSuspended #AccessSuspended #made) asArray equals: (self entriesOf: log)
]

{ #category : #'tests - lent' }
ConformanceSelectedRegionTest >> testTheHolderAllocatesUnderAnExclusiveBorrowAlone [
	<conforms: 'F-34.3-265'>
	| shared whole log |
	"§34.3 'the holder of that borrow allocating into the region during the borrow, and under a
	read-only borrow that prohibits membership growth an allocation by its holder signaling
	AccessSuspended' (§4.12.2, §4.15.5): the holder's authority is the region's own, which every
	holder of a shared region has, not the borrow's."
	shared := SharedRegion create.
	whole := shared control wholeRegionFootprint.
	log := self newLog.
	{ BorrowRequest exclusive: whole. BorrowRequest readOnly: whole } do: [ :plan |
		TaskScope run: [ :scope |
			scope
				fork: [
					shared allocateDuring: [
						ConformanceBorrowCase
							logEntry: (ConformanceSelectedRegionTest outcomeOf: [ Array new: 1 ])
							in: log ] ]
				under: plan.
			scope join ] ].
	self assert: #(#made #AccessSuspended) asArray equals: (self entriesOf: log)
]

{ #category : #'tests - lent' }
ConformanceSelectedRegionTest >> testAReadOnlyBorrowOfTheWholeRegionRefusesItsOwner [
	<conforms: 'F-34.3-266'>
	| region data outcomes |
	"§34.3 'the same under a read-only borrow of the whole region by a child with private allocation:
	the owner's allocation signaling AccessSuspended, its reads of the region continuing, and an
	exception that it constructs during the borrow being signaled and handled' (§4.15.5, §4.21.6)."
	region := self newRegion.
	data := region allocateDuring: [ Array with: #read ].
	outcomes := Array new: 4.
	TaskScope run: [ :scope | | child |
		child := scope
			fork: [ Checkpoint await: #refused266 ]
			under: (BorrowRequest readOnly: (self wholeOf: region)) , AllocationRequest private.
		region allocateDuring: [
			outcomes at: 1 put: (self outcomeOf: [ Array new: 1 ]).
			outcomes at: 2 put: (data at: 1).
			outcomes at: 3 put: ([ Error new messageText: #constructed; signal ]
				on: Error
				do: [ :e | e return: e messageText ]).
			Checkpoint reach: #refused266.
			child value.
			outcomes at: 4 put: (self outcomeOf: [ Array new: 1 ]) ] ].
	self assert: #(#AccessSuspended #read #constructed #made) asArray equals: outcomes
]

{ #category : #'tests - shared regions' }
ConformanceSelectedRegionTest >> testAValueWithAnOwnedReferenceCompletesUnderTheSelection [
	<conforms: 'F-34.3-459'>
	| shared slot owned value |
	"§34.3 'a value completed while a shared region is selected and embedding an exclusively owned
	reference: completion succeeding, and a store of the value into a slot of an object of the
	region failing with BoundaryViolation' (§4.14.5 'Stored references')."
	shared := SharedRegion create.
	owned := Array with: #owned.
	slot := shared allocateDuring: [ Array new: 1 ].
	value := shared allocateDuring: [ 1 -> owned ].
	self assert: value isCompleted.
	self assert: value value == owned.
	self should: [ slot at: 1 put: value ] raise: BoundaryViolation.
	self assert: (slot at: 1) isNil
]

{ #category : #'tests - shared regions' }
ConformanceSelectedRegionTest >> testASharedRegionRefusesABlockCreatedWhileItIsSelected [
	<conforms: 'F-34.3-523'>
	| shared slot |
	"§34.3 'an ordinary block created while a shared region is selected not being an object of the
	region: a store of it into a slot of an object of the region failing with BoundaryViolation, the
	slot unchanged' (§4.14.5)."
	shared := SharedRegion create.
	slot := shared allocateDuring: [ Array with: #unchanged ].
	shared allocateDuring: [
		self should: [ slot at: 1 put: [ 3 ] ] raise: BoundaryViolation ].
	self assert: #unchanged equals: (slot at: 1)
]

{ #category : #'tests - shared regions' }
ConformanceSelectedRegionTest >> testABlockUnderASharedSelectionCapturesPrivateStorage [
	<conforms: 'F-34.3-525'>
	| shared owned var count block |
	"§34.3 'a block created while a shared region is selected capturing a reference that is not
	admissible for repeated sharing, and being evaluated by its creator, without BoundaryViolation'
	(§6.8.11), inside the selection and after it."
	shared := SharedRegion create.
	owned := Array with: 5.
	count := 0.
	block := shared allocateDuring: [ | made |
		made := [ count := count + (owned at: 1) ].
		made value.
		made ].
	block value.
	self assert: 10 equals: count
]

{ #category : #'tests - shared regions' }
ConformanceSelectedRegionTest >> testASharedSelectionRelaxesNoCaptureOfASafeCallable [
	<conforms: 'F-34.3-526'>
	<expectsBoundaryRejection>
	| shared owned var callable |
	"§34.3 'the construction of a safe callable from that block being rejected for the inadmissible
	capture, with no callable established (§6.9.3)'."
	shared := SharedRegion create.
	owned := Array with: 5.
	shared allocateDuring: [
		self should: [ callable := [ owned at: 1 ] asSafeCallable ] raise: InvalidCapture ].
	self assert: callable isNil
]

{ #category : #'tests - shared regions' }
ConformanceSelectedRegionTest >> testASafeCallableMadeUnderTheSelectionIsStoredAndInvokedElsewhere [
	<conforms: 'F-34.3-527'>
	| shared slot |
	"§34.3 'a safe callable constructed from a block that was created while a shared region is
	selected, and whose captures are all admissible for repeated sharing, being stored into an
	object of the region and invoked by another process' (§6.9, §4.14.5)."
	shared := SharedRegion create.
	slot := shared allocateDuring: [
		[ :factor | Array with: [ :x | x * factor ] asSafeCallable ] value: 3 ].
	self assert: 21 equals: (Task execute: [ (slot at: 1) value: 7 ]) observation value
]

{ #category : #'tests - shared regions' }
ConformanceSelectedRegionTest >> testAPrivateReceiverIsReportedUnderASharedSelection [
	<conforms: 'F-34.3-528'>
	| shared owned |
	"§34.3 'an exception that the runtime signals while a shared region is selected, for a message
	not understood by a privately owned receiver, being created and delivered without
	BoundaryViolation' (§4.14.5)."
	shared := SharedRegion create.
	owned := Array with: 5.
	self assert: (shared allocateDuring: [
		[ owned noSuchMessage ]
			on: MessageNotUnderstood
			do: [ :e | e return: e receiver == owned ] ])
]

{ #category : #'tests - shared regions' }
ConformanceSelectedRegionTest >> testAConstructedExceptionIsNoObjectOfTheSharedRegion [
	<conforms: 'F-34.3-529'>
	| shared slot owned handled |
	"§34.3 'an exception that application code constructs while a shared region is selected, with a
	reference to privately owned storage stored into one of its fields: the store being accepted, a
	handler of the same execution receiving it, and a store of the exception into an object of the
	region failing with BoundaryViolation (§4.14.5)'."
	shared := SharedRegion create.
	owned := Array with: 5.
	slot := shared allocateDuring: [ Array new: 1 ].
	handled := shared allocateDuring: [
		[ (ConformanceNotingFailure about: owned) signal ]
			on: ConformanceNotingFailure
			do: [ :e | e return: e ] ].
	self assert: handled subject == owned.
	self should: [ slot at: 1 put: handled ] raise: BoundaryViolation.
	self assert: (slot at: 1) isNil
]

{ #category : #'tests - shared regions' }
ConformanceSelectedRegionTest >> testWhatTheConstructorOfAnExceptionAllocatesFollowsTheSelection [
	<conforms: 'F-34.3-530'>
	| shared slot failure |
	"§34.3 'an object that the constructor of such an exception allocates besides the exception being
	an object of the selected shared region' (§4.14.5): it takes no private reference, and an object
	of the region takes it."
	shared := SharedRegion create.
	slot := shared allocateDuring: [ Array new: 1 ].
	failure := shared allocateDuring: [ ConformanceNotingFailure about: #subject ].
	self should: [ failure notes at: 1 put: (Array with: 5) ] raise: BoundaryViolation.
	slot at: 1 put: failure notes.
	self assert: (slot at: 1) == failure notes
]
