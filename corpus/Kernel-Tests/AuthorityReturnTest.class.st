"Authority that comes back while a transaction's attempt runs (spec §3.4.1, §16.3, §16.4; ADR-019
C.2, D.3; ADR-018 B.6). Owner-only storage carries no versions: an attempt reads and writes it
plainly, because nobody else can reach it. An event of another execution can give an attempt such
storage after it began. The tests cover three: the return of a borrow, the return of an allocation
lease, explicit or a child's default one, and the acceptance of a message whose unit becomes the
property of the actor whose turn runs the attempt. What the storage then holds is newer than the
attempt's first shared reads may be, so the attempt uses the authority only under a view that
contains the event: it extends its read version past the event, which revalidates its shared reads,
and retries when one is stale.

Every schedule has one form. The attempt reads a shared flag, 0, and lets the other execution go on;
that one sets the flag to 1, writes the owner-only storage and gives it back; then the attempt
reaches the storage. No serialization has the flag's 0 beside the storage's new contents, so the
attempt must run again and answer #(1 1), having begun twice. Where the other execution leaves the
flag alone, the extension succeeds and the attempt begins once. The orders are made with
checkpoints, whose arrivals no rollback undoes: Checkpoint await: answers at once in the second
attempt. Each round names its checkpoints apart, so that a test makes several rounds.

A closed child runs again alone after a conflict of its own, but not after one its parent's reads
have: then the whole transaction runs again. Two tests hold this for the export of a failure, one of
them with a shared region's object, where nothing comes back, and two for the specifications of
temporary footprints, which lie in a shared region as well."
Class {
	#name : #AuthorityReturnTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #rounds }
AuthorityReturnTest class >> mark: aSymbol round: aString [
	"The checkpoint name of the mark aSymbol in the round aString."
	^ (aSymbol , aString) asSymbol
]

{ #category : #rounds }
AuthorityReturnTest class >> attemptRound: aString flag: aFlag reading: aBlock [
	"One transaction: the flag read, the other execution let go and awaited, then what aBlock
	answers of the storage that came back. Answers { the flag. aBlock's answer }."
	^ Transaction atomic: [ | first second |
		first := aFlag at: 1.
		Checkpoint reach: (self mark: #attemptRead round: aString).
		Checkpoint await: (self mark: #givenBack round: aString).
		second := aBlock value.
		first = second ifFalse: [ Checkpoint reach: (self mark: #mixed round: aString) ].
		{ first. second } ]
]

{ #category : #rounds }
AuthorityReturnTest class >> borrowRound: aString of: anObject footprint: aFootprint setting: aNumber changing: aChange reading: aReading [
	^ self
		borrowRound: aString
		of: anObject
		footprint: aFootprint
		setting: aNumber
		changing: aChange
		readingWith: [ self perform: aReading with: anObject ]
]

{ #category : #rounds }
AuthorityReturnTest class >> borrowRound: aString of: anObject footprint: aFootprint setting: aNumber changing: aChange readingWith: aBlock [
	^ self
		borrowRound: aString
		of: anObject
		footprint: aFootprint
		setting: aNumber
		changing: aChange
		attempting: [ :flag | self attemptRound: aString flag: flag reading: aBlock ]
]

{ #category : #rounds }
AuthorityReturnTest class >> borrowRound: aString of: anObject footprint: aFootprint setting: aNumber changing: aChange attempting: aBlock [
	"A child holds an exclusive borrow of anObject while the scope's owner begins an attempt; it sets
	the flag to aNumber, evaluates aChange with the object and returns its borrow. Answers aBlock's
	answer for the flag: aBlock runs the attempt."
	| flag |
	flag := SharedStorage size: 1 initial: 0.
	^ TaskScope run: [ :scope |
		scope
			fork: [ :authority |
				Checkpoint await: (self mark: #attemptRead round: aString).
				aNumber = 0 ifFalse: [ flag at: 1 put: aNumber ].
				self perform: aChange with: anObject.
				authority leases first return.
				Checkpoint reach: (self mark: #givenBack round: aString) ]
			under: (BorrowRequest exclusive: aFootprint).
		aBlock value: flag ]
]

{ #category : #rounds }
AuthorityReturnTest class >> exceptionIn: aRegion [
	"An exception that belongs to aRegion and is lent with it: one that a structured child, whose
	default allocation lease led there, made and left when it settled (§4.17.1). The region's owner
	makes none there itself, whatever it has selected (§4.12.2, §4.14.5)."
	^ (aRegion allocateDuring: [
		#(1) parallelCollect: [ :each | Error new messageText: 'entry'; yourself ] ]) first
]

{ #category : #accesses }
AuthorityReturnTest class >> writeSlot: anArray [
	anArray at: 1 put: 1
]

{ #category : #accesses }
AuthorityReturnTest class >> readSlot: anArray [
	^ anArray at: 1
]

{ #category : #accesses }
AuthorityReturnTest class >> writeAndReadSlot: anArray [
	"The attempt's first access is a write."
	anArray at: 2 put: 7.
	^ anArray at: 1
]

{ #category : #accesses }
AuthorityReturnTest class >> readCopy: anArray [
	^ anArray copy at: 1
]

{ #category : #accesses }
AuthorityReturnTest class >> readReplaced: anArray [
	"replaceFrom:to:with:startingAt: reads the storage in one bulk access."
	^ (Array new: 2)
		replaceFrom: 1 to: 2 with: anArray startingAt: 1;
		at: 1
]

{ #category : #accesses }
AuthorityReturnTest class >> readArguments: anArray [
	"A primitive that spreads an Array reads it at once."
	^ [ :a :b | a ] valueWithArguments: anArray
]

{ #category : #accesses }
AuthorityReturnTest class >> appendTo: aStringBuilder [
	aStringBuilder nextPutAll: 'X'
]

{ #category : #accesses }
AuthorityReturnTest class >> readContents: aStringBuilder [
	"1 when the builder holds what appendTo: appended to its eight characters."
	^ aStringBuilder contents size - 8
]

{ #category : #accesses }
AuthorityReturnTest class >> readThroughAMember: anArray footprint: aFootprint [
	"A closed child of the attempt reads the slot under a transaction-local borrow the attempt
	grants it: the grant takes no access of the attempt's own."
	^ (#(1)
		parallelCollect: [ :i | anArray at: 1 ]
		under: (BorrowRequest exclusiveEach: { aFootprint })) first
]

{ #category : #accesses }
AuthorityReturnTest class >> changeText: anException [
	anException messageText: 'changed'
]

{ #category : #accesses }
AuthorityReturnTest class >> readDescription: anException [
	"1 when the description the trusted encoder makes of anException has the changed text."
	^ (FailureDescription of: anException) messageText = 'changed' ifTrue: [ 1 ] ifFalse: [ 0 ]
]

{ #category : #accesses }
AuthorityReturnTest class >> readDescriptionOfCause: anException [
	"As readDescription:, with anException the cause of a failure of the attempt's own, which the
	encoder reaches by itself."
	| outer |
	outer := Error new messageText: 'outer'; cause: anException; yourself.
	^ (FailureDescription of: outer) causes first messageText = 'changed'
		ifTrue: [ 1 ]
		ifFalse: [ 0 ]
]

{ #category : #accesses }
AuthorityReturnTest class >> causedBy: anException [
	"A failure of the running execution's own with anException as its cause."
	^ Error new messageText: 'outer'; cause: anException; yourself
]

{ #category : #accesses }
AuthorityReturnTest class >> textOfCauseIn: aFailure [
	"1 when the first cause of aFailure, a description, has the changed text."
	^ aFailure causes first messageText = 'changed' ifTrue: [ 1 ] ifFalse: [ 0 ]
]

{ #category : #accesses }
AuthorityReturnTest class >> memberFailsWith: anException footprint: aFootprint [
	"A closed child fails with anException as the cause: its boundary's export alone reads it."
	^ [ #(1)
			parallelCollect: [ :i | (self causedBy: anException) signal. i ]
			under: (BorrowRequest readOnly: aFootprint).
		0 ]
		on: CollectionFailure
		do: [ :e | e return: (self textOfCauseIn: (e failures at: 1)) ]
]

{ #category : #accesses }
AuthorityReturnTest class >> memberDescribes: anException footprint: aFootprint [
	"A closed child describes a failure of its own with anException as the cause."
	^ (#(1)
		parallelCollect: [ :i |
			self textOfCauseIn: (FailureDescription of: (self causedBy: anException)) ]
		under: (BorrowRequest readOnly: aFootprint)) first
]

{ #category : #accesses }
AuthorityReturnTest class >> sourceOf: aProjectedReport [
	"1 when the description of a report holds the changed source."
	^ (aProjectedReport fieldAt: #source) = 'changed' ifTrue: [ 1 ] ifFalse: [ 0 ]
]

{ #category : #accesses }
AuthorityReturnTest class >> memberDescribesReport: aReport [
	"A closed child describes a failure whose #projection field holds aReport."
	^ (#(1) parallelCollect: [ :i | | description |
		description := FailureDescription of: (ProjectionFailureFixture report: aReport).
		self sourceOf: (description fieldAt: #report ifAbsent: [ nil ]) ]) first
]

{ #category : #accesses }
AuthorityReturnTest class >> memberFailsWithReport: aReport [
	"A closed child fails with aReport in the failure's #projection field."
	^ [ #(1) parallelCollect: [ :i | (ProjectionFailureFixture report: aReport) signal. i ]. 0 ]
		on: CollectionFailure
		do: [ :e |
			e return: (self sourceOf: ((e failures at: 1) fieldAt: #report ifAbsent: [ nil ])) ]
]

{ #category : #accesses }
AuthorityReturnTest class >> memberLayerFailsWithReport: aReport [
	"A layer of a closed child fails so: the layer's boundary exports the failure, and the child
	handles its reconstruction."
	^ (#(1) parallelCollect: [ :i |
		[ Transaction atomicNested: [ (ProjectionFailureFixture report: aReport) signal. 0 ] ]
			on: ProjectionFailureFixture
			do: [ :e | e return: (self sourceOf: e report) ] ]) first
]

{ #category : #accesses }
AuthorityReturnTest class >> memberDescribesRanges: specifications in: aRegion [
	"A closed child describes a range of an Array of its lease's by specifications, a one-element
	Array of { first. count } pairs: 1 when the count read is the changed one, 2, 0 when it is the
	old one, 1, or the class name of the error met."
	^ (#(1)
		parallelCollect: [ :i :authority | | lease array |
			lease := authority allocationNamed: #growth.
			array := lease allocateDuring: [ Array new: 4 ].
			[ (lease temporaryDisjointRangesOf: array specifications: specifications) first length - 1 ]
				on: Error
				do: [ :e | e return: e class name asSymbol ] ]
		under: (AllocationRequest into: aRegion named: #growth)) first
]

{ #category : #accesses }
AuthorityReturnTest class >> replaceFirstOf: specifications by: aPair [
	specifications at: 1 put: aPair
]

{ #category : #accesses }
AuthorityReturnTest class >> changeFirstOf: specifications to: aPair [
	(specifications at: 1) at: 2 put: (aPair at: 2)
]

{ #category : #accesses }
AuthorityReturnTest class >> changeReport: aReport [
	aReport setSource: 'changed' errors: nil tree: nil
]

{ #category : #rounds }
AuthorityReturnTest class >> awaitLeaseReturns: aNumber [
	"Yield until the runtime recorded aNumber lease returns (#leaseReturned, ADR-018 I): the last
	one of a child is recorded once its default allocation lease has ended too."
	[ (RuntimeDiagnostics checkpointTrace count: [ :each | each == #leaseReturned ]) < aNumber ]
		whileTrue: [ Processor yield ]
]

{ #category : #rounds }
AuthorityReturnTest class >> nodeGrownIn: aRegion explicitly: aBoolean flag: aFlag [
	"A child allocates an Array in aRegion's domain — under an explicit allocation lease, or under
	its default one —, installs it in a slot it borrows and returns that borrow; the owner takes the
	reference and begins its attempt; then the child writes the Array and its lease ends. Answers
	what the attempt saw."
	| slots footprint plan |
	slots := aRegion allocateDuring: [ Array new: 1 ].
	footprint := aRegion registerSubregionContaining: (Array with: slots).
	plan := aBoolean
		ifTrue: [ CapturePlan
			snapshotting: nil
			borrowing: { BorrowRequest exclusive: footprint }
			allocating: { AllocationRequest into: aRegion named: #growth } ]
		ifFalse: [ CapturePlan
			snapshotting: nil
			borrowing: {
				BorrowRequest exclusive: footprint.
				BorrowRequest exclusive: (self heldBorrowIn: aRegion) }
			allocating: nil ].
	^ aRegion allocateDuring: [
		TaskScope run: [ :scope | | node |
			scope
				fork: [ :authority | | mine |
					mine := aBoolean
						ifTrue: [
							(authority allocationNamed: #growth)
								allocateDuring: [ (Array new: 1) at: 1 put: 0; yourself ] ]
						ifFalse: [ (Array new: 1) at: 1 put: 0; yourself ].
					slots at: 1 put: mine.
					authority leases first return.
					Checkpoint reach: #installed.
					Checkpoint await: #attemptReadGrown.
					aFlag at: 1 put: 1.
					mine at: 1 put: 1 ]
				under: plan.
			Checkpoint await: #installed.
			node := slots at: 1.
			Transaction atomic: [ | first second |
				first := aFlag at: 1.
				Checkpoint reach: #attemptReadGrown.
				self awaitLeaseReturns: 2.
				second := node at: 1.
				first = second ifFalse: [ Checkpoint reach: #mixedGrown ].
				{ first. second } ] ] ]
]

{ #category : #rounds }
AuthorityReturnTest class >> heldBorrowIn: aRegion [
	"A footprint of its own, whose borrow a child keeps until it settles: the runtime records the
	#leaseReturned of a settling holder of leases."
	^ aRegion registerSubregionContaining: (Array with: (aRegion allocateDuring: [ Array new: 1 ]))
]

{ #category : #rounds }
AuthorityReturnTest >> arrivalsAt: aSymbol round: aString [
	"How many times the round's mark was passed: arrivals survive rollback (ADR-019 P)."
	| name |
	name := AuthorityReturnTest mark: aSymbol round: aString.
	^ RuntimeDiagnostics checkpointTrace count: [ :each | each == name ]
]

{ #category : #rounds }
AuthorityReturnTest >> assertSubLeaseRound: aKind attempting: aSelector [
	"The attempt that read the flag before the return and reached the storage after it ran again and
	saw both from after it."
	self
		assert: #(1 1) asArray
		equals: (AuthorityReturnTest subLeaseRound: aKind attempting: aSelector).
	self assert: 2 equals: (self arrivalsAt: #attemptRead round: aSelector).
	self assert: 0 equals: (self arrivalsAt: #mixed round: aSelector)
]

{ #category : #rounds }
AuthorityReturnTest >> borrowRound: aString setting: aNumber reading: aReading [
	| region array footprint |
	region := OwnedRegion create.
	array := region allocateDuring: [ (Array new: 2) at: 1 put: 0; at: 2 put: 0; yourself ].
	footprint := region registerSubregionContaining: (Array with: array).
	^ AuthorityReturnTest
		borrowRound: aString
		of: array
		footprint: footprint
		setting: aNumber
		changing: #writeSlot:
		reading: aReading
]

{ #category : #tests }
AuthorityReturnTest >> testAnExclusiveBorrowReturnedInAnAttempt [
	"A child's exclusive borrow returns after the attempt read the flag, read by a slot access and by
	the bulk primitives: the attempt runs again and never sees the mixed state."
	#(#readSlot: #readCopy: #readReplaced: #readArguments:) do: [ :reading |
		| round |
		round := reading asString.
		self assert: #(1 1) asArray equals: (self borrowRound: round setting: 1 reading: reading).
		self assert: 2 equals: (self arrivalsAt: #attemptRead round: round).
		self assert: 0 equals: (self arrivalsAt: #mixed round: round) ]
]

{ #category : #tests }
AuthorityReturnTest >> testAnAttemptWhoseReadsStillHoldGoesOn [
	"The other execution leaves the flag alone: the view extends past the return, and the attempt
	that began before it commits what the storage holds now, without a retry."
	#(#readSlot: #readCopy: #readReplaced: #readArguments:) do: [ :reading |
		| round |
		round := reading asString.
		self assert: #(0 1) asArray equals: (self borrowRound: round setting: 0 reading: reading).
		self assert: 1 equals: (self arrivalsAt: #attemptRead round: round) ]
]

{ #category : #tests }
AuthorityReturnTest >> testARangeBorrowReturnedInAnAttempt [
	"The borrow covers one slot of the Array; the attempt reaches the slot, and the whole Array, in
	one access each."
	#(#readSlot: #readCopy:) do: [ :reading |
		| round region array footprint |
		round := reading asString.
		region := OwnedRegion create.
		array := region allocateDuring: [ (Array new: 2) at: 1 put: 0; at: 2 put: 0; yourself ].
		footprint := region registerRangeOf: array from: 1 length: 1.
		self assert: #(1 1) asArray equals: (AuthorityReturnTest
			borrowRound: round of: array footprint: footprint setting: 1 changing: #writeSlot: reading: reading).
		self assert: 2 equals: (self arrivalsAt: #attemptRead round: round).
		self assert: 0 equals: (self arrivalsAt: #mixed round: round) ]
]

{ #category : #tests }
AuthorityReturnTest >> testAReturnedByteBufferIsReadUnderAViewWithTheReturn [
	"Bytes and a StringBuilder's buffer, which the string primitives read in bulk."
	| region bytes texts builder |
	region := OwnedRegion create.
	bytes := region allocateDuring: [ ByteBuffer new: 4 ].
	self assert: #(1 1) asArray equals: (AuthorityReturnTest
		borrowRound: 'bytes' of: bytes
		footprint: (region registerSubregionContaining: (Array with: bytes))
		setting: 1 changing: #writeSlot: reading: #readSlot:).
	self assert: 2 equals: (self arrivalsAt: #attemptRead round: 'bytes').
	texts := OwnedRegion create.
	builder := texts allocateDuring: [ StringBuilder new nextPutAll: 'abcdefgh'; yourself ].
	self assert: #(1 1) asArray equals: (AuthorityReturnTest
		borrowRound: 'builder' of: builder
		footprint: texts control wholeRegionFootprint
		setting: 1 changing: #appendTo: reading: #readContents:).
	self assert: 2 equals: (self arrivalsAt: #attemptRead round: 'builder')
]

{ #category : #tests }
AuthorityReturnTest >> testAReadOnlyBorrowReturnedInAnAttemptGivesBackTheRightToWrite [
	"While the child reads under a read-only borrow the owner may read, not write. The attempt
	reads the flag, 0; the child sets it, reads the slot, 0, and returns; the attempt writes the
	slot. Its view must hold the return, else it would come before the child, by the flag, and after
	it, by the slot. It writes no shared location, so that no commit would validate its reads."
	| region array footprint flag seen |
	flag := SharedStorage size: 1 initial: 0.
	region := OwnedRegion create.
	array := region allocateDuring: [ (Array new: 1) at: 1 put: 0; yourself ].
	footprint := region registerSubregionContaining: (Array with: array).
	seen := TaskScope run: [ :scope | | reader attempt |
		reader := scope
			fork: [ :authority | | value |
				Checkpoint await: #attemptReadOnly.
				flag at: 1 put: 1.
				value := array at: 1.
				authority leases first return.
				Checkpoint reach: #givenBackReadOnly.
				value ]
			under: (BorrowRequest readOnly: footprint).
		attempt := Transaction atomic: [ | first |
			first := flag at: 1.
			array at: 1.
			Checkpoint reach: #attemptReadOnly.
			Checkpoint await: #givenBackReadOnly.
			array at: 1 put: 1.
			first ].
		{ attempt. reader value } ].
	self assert: #(1 0) asArray equals: seen.
	self assert: 1 equals: (array at: 1).
	self assert: 2 equals: (self arrivalsAt: #attemptRead round: 'Only')
]

{ #category : #tests }
AuthorityReturnTest >> testAnAllocationLeaseEndedInAnAttempt [
	"The fresh storage of a child's allocation lease comes back to the owner of its destination when
	the child settles."
	| flag |
	flag := SharedStorage size: 1 initial: 0.
	self
		assert: #(1 1) asArray
		equals: (AuthorityReturnTest nodeGrownIn: OwnedRegion create explicitly: true flag: flag).
	self assert: 2 equals: (self arrivalsAt: #attemptRead round: 'Grown').
	self assert: 0 equals: (self arrivalsAt: #mixed round: 'Grown')
]

{ #category : #tests }
AuthorityReturnTest >> testADefaultAllocationLeaseEndedInAnAttempt [
	"As testAnAllocationLeaseEndedInAnAttempt for a child without a lease in its plan, which
	allocates under its default one (§4.3)."
	| flag |
	flag := SharedStorage size: 1 initial: 0.
	self
		assert: #(1 1) asArray
		equals: (AuthorityReturnTest nodeGrownIn: OwnedRegion create explicitly: false flag: flag).
	self assert: 2 equals: (self arrivalsAt: #attemptRead round: 'Grown').
	self assert: 0 equals: (self arrivalsAt: #mixed round: 'Grown')
]

{ #category : #tests }
AuthorityReturnTest >> testAClosedChildTakesReturnedAuthorityUnderTheTransactionsView [
	"The attempt read the flag before the borrow came back, and lends the storage to a closed child
	afterwards: the child's access finds the attempt's read stale, and the whole transaction runs
	again (§16.4, §20.4)."
	| region array footprint |
	region := OwnedRegion create.
	array := region allocateDuring: [ (Array new: 2) at: 1 put: 0; yourself ].
	footprint := region registerSubregionContaining: (Array with: array).
	self assert: #(1 1) asArray equals: (AuthorityReturnTest
		borrowRound: 'member' of: array footprint: footprint setting: 1 changing: #writeSlot:
		readingWith: [ AuthorityReturnTest readThroughAMember: array footprint: footprint ]).
	self assert: 2 equals: (self arrivalsAt: #attemptRead round: 'member').
	self assert: 0 equals: (self arrivalsAt: #mixed round: 'member')
]

{ #category : #tests }
AuthorityReturnTest >> testALayerTakesReturnedAuthorityUnderTheTransactionsView [
	"The access runs in an atomicNested: layer of the attempt that read the flag."
	| region array |
	region := OwnedRegion create.
	array := region allocateDuring: [ (Array new: 2) at: 1 put: 0; yourself ].
	self assert: #(1 1) asArray equals: (AuthorityReturnTest
		borrowRound: 'layer' of: array
		footprint: (region registerSubregionContaining: (Array with: array))
		setting: 1 changing: #writeSlot:
		readingWith: [ Transaction atomicNested: [ array at: 1 ] ]).
	self assert: 2 equals: (self arrivalsAt: #attemptRead round: 'layer').
	self assert: 0 equals: (self arrivalsAt: #mixed round: 'layer')
]

{ #category : #tests }
AuthorityReturnTest >> testAUnitAcceptedByTheActorWhoseTurnRunsTheAttempt [
	<conforms: 'F-34.3-568'>
	"The turn sent the unit away and kept an alias; the other actor's turn writes the unit and
	sends it back while the first turn's attempt runs: from the message's acceptance on the unit
	is the actor's, not from the turn that will handle the message (§14.2, §15.2)."
	| log first second |
	log := SharedStorage size: 3 initial: 0.
	first := (Actor
		spawn: AuthorityReturnActor
		with: (ActorSpec build: [ :spec | spec name: 'first'; arguments: log ])) reference.
	second := (Actor
		spawn: AuthorityReturnActor
		with: (ActorSpec build: [ :spec | spec name: 'second'; arguments: log ])) reference.
	first send: #keepAliasAndSendTo: with: second.
	(first request: #yourself) value.
	self assert: #(1 1) asArray equals: { log at: 2. log at: 3 }.
	self assert: 2 equals: (self arrivalsAt: #attemptRead round: 'message').
	self assert: 0 equals: (self arrivalsAt: #mixed round: 'message')
]

{ #category : #tests }
AuthorityReturnTest >> testAUnitThatComesBackWhileTheTurnGoesOn [
	<conforms: 'F-34.3-569'>
	"§15.11.4: the turn that is active at the acceptance uses the unit from then on, and a transaction that it begins later
	reads what the other actor wrote."
	| log first second |
	log := SharedStorage size: 3 initial: 0.
	first := (Actor
		spawn: AuthorityReturnActor
		with: (ActorSpec build: [ :spec | spec name: 'firstOfTwo'; arguments: log ])) reference.
	second := (Actor
		spawn: AuthorityReturnActor
		with: (ActorSpec build: [ :spec | spec name: 'secondOfTwo'; arguments: log ])) reference.
	(first request: #readOnceItIsBack: with: second) value.
	self assert: { #refused. 5. 5 } equals: { log at: 1. log at: 2. log at: 3 }
]

{ #category : #tests }
AuthorityReturnTest >> testADescriptionOfAReturnedExceptionHoldsTheReturn [
	"FailureDescription of: inside the attempt: the exception that came back, or a cause of one the
	attempt made. A read the attempt cannot keep is its retry, not a failure to describe."
	#(#readDescription: #readDescriptionOfCause:) do: [ :reading |
		| round region exception |
		round := reading asString.
		region := OwnedRegion create.
		exception := AuthorityReturnTest exceptionIn: region.
		self assert: #(1 1) asArray equals: (AuthorityReturnTest
			borrowRound: round of: exception
			footprint: region control wholeRegionFootprint
			setting: 1 changing: #changeText: reading: reading).
		self assert: 2 equals: (self arrivalsAt: #attemptRead round: round).
		self assert: 0 equals: (self arrivalsAt: #mixed round: round) ]
]

{ #category : #tests }
AuthorityReturnTest >> testAFailureLeavesTheAttemptWithOneView [
	"The attempt fails with the flag it read in the failure's text and the object that came back in
	a #projection field (ADR-016 §3): what crosses the abort boundary is one view, so the export
	retries instead of describing the object, or of calling it unreadable (ADR-019 L.3)."
	| region report seen |
	region := OwnedRegion create.
	report := region allocateDuring: [ ProjectionReportFixture source: 'entry' errors: nil tree: nil ].
	seen := AuthorityReturnTest
		borrowRound: 'failure' of: report
		footprint: (region registerSubregionContaining: (Array with: report))
		setting: 1 changing: #changeReport:
		attempting: [ :flag |
			[ Transaction atomic: [ | first |
				first := flag at: 1.
				Checkpoint reach: #attemptReadfailure.
				Checkpoint await: #givenBackfailure.
				(ProjectionFailureFixture report: report) signal: first printString ] ]
				on: ProjectionFailureFixture
				do: [ :e | e return: { e messageText. e report fieldAt: #source } ] ].
	self assert: #('1' 'changed') asArray equals: seen.
	self assert: 2 equals: (self arrivalsAt: #attemptRead round: 'failure')
]

{ #category : #tests }
AuthorityReturnTest >> testAClosedChildsExportOfAReturnedCauseRetriesTheTransaction [
	"A closed child's failure, or its description of one, has a cause that came back after the
	parent read the flag. The stale read is the parent's, so the child running again alone would
	meet it for ever: the conflict travels with the export and the whole transaction runs again
	(ADR-020 E.1-E.3)."
	#(#memberFailsWith:footprint: #memberDescribes:footprint:) do: [ :reading |
		| round region exception footprint |
		round := reading asString.
		region := OwnedRegion create.
		exception := AuthorityReturnTest exceptionIn: region.
		footprint := region control wholeRegionFootprint.
		self assert: #(1 1) asArray equals: (AuthorityReturnTest
			borrowRound: round of: exception footprint: footprint setting: 1 changing: #changeText:
			readingWith: [
				AuthorityReturnTest perform: reading with: exception with: footprint ]).
		self assert: 2 equals: (self arrivalsAt: #attemptRead round: round) ]
]

{ #category : #tests }
AuthorityReturnTest >> testAClosedChildsExportOfAChangedSharedObjectRetriesTheTransaction [
	"No storage comes back here: an export of a closed child, or of a layer of one, reads a shared
	region's object that another transaction changed together with the flag the parent had read.
	The conflict is the same, and so is its end."
	#(#memberDescribesReport: #memberFailsWithReport: #memberLayerFailsWithReport:) do: [ :reading |
		| round flag report seen |
		round := reading asString.
		flag := SharedStorage size: 1 initial: 0.
		report := SharedRegion create
			allocateDuring: [ ProjectionReportFixture source: 'entry' errors: nil tree: nil ].
		seen := TaskScope run: [ :scope |
			scope fork: [
				Checkpoint await: (AuthorityReturnTest mark: #attemptRead round: round).
				Transaction atomic: [
					flag at: 1 put: 1.
					AuthorityReturnTest changeReport: report ].
				Checkpoint reach: (AuthorityReturnTest mark: #givenBack round: round) ].
			AuthorityReturnTest
				attemptRound: round
				flag: flag
				reading: [ AuthorityReturnTest perform: reading with: report ] ].
		self assert: #(1 1) asArray equals: seen.
		self assert: 2 equals: (self arrivalsAt: #attemptRead round: round) ]
]

{ #category : #rounds }
AuthorityReturnTest >> specificationRound: aChange [
	"A closed child reads specifications in a shared region after another transaction set the flag
	its parent had read and performed aChange on them, which makes the count of the only pair 2.
	The transaction before the round moves the clock past the writes that made the Arrays, so that
	only what aChange writes is newer than the attempt."
	| round flag region shared specifications changed |
	round := aChange asString.
	flag := SharedStorage size: 1 initial: 0.
	region := OwnedRegion create.
	shared := SharedRegion create.
	specifications := shared allocateDuring: [ Array with: (Array with: 1 with: 1) ].
	changed := shared allocateDuring: [ Array with: 1 with: 2 ].
	Transaction atomic: [ flag at: 1 put: 0 ].
	^ TaskScope run: [ :scope |
		scope fork: [
			Checkpoint await: (AuthorityReturnTest mark: #attemptRead round: round).
			Transaction atomic: [
				flag at: 1 put: 1.
				AuthorityReturnTest perform: aChange with: specifications with: changed ].
			Checkpoint reach: (AuthorityReturnTest mark: #givenBack round: round) ].
		AuthorityReturnTest
			attemptRound: round
			flag: flag
			reading: [ AuthorityReturnTest memberDescribesRanges: specifications in: region ] ]
]

{ #category : #tests }
AuthorityReturnTest >> testAChangedArrayOfRangeSpecificationsRetriesTheTransaction [
	"A closed child reads the specifications of temporary footprints (§4.23.4) in its transaction's
	view: a stale Array of them is the transaction's retry, not an OwnershipError the child could
	handle."
	self assert: #(1 1) asArray equals: (self specificationRound: #replaceFirstOf:by:).
	self assert: 2 equals: (self arrivalsAt: #attemptRead round: 'replaceFirstOf:by:')
]

{ #category : #tests }
AuthorityReturnTest >> testAChangedRangeSpecificationRetriesTheTransaction [
	"As above, where only the pair { first. count } changed: no InvalidFootprint."
	self assert: #(1 1) asArray equals: (self specificationRound: #changeFirstOf:to:).
	self assert: 2 equals: (self arrivalsAt: #attemptRead round: 'changeFirstOf:to:')
]

{ #category : #tests }
AuthorityReturnTest >> testAWriteAfterTheReturnIsRolledBackToWhatCameBack [
	"The attempt writes what came back. Its access retries it before anything is logged, so the next
	attempt adds to the borrower's 1, once."
	| region array footprint |
	region := OwnedRegion create.
	array := region allocateDuring: [ (Array new: 2) at: 1 put: 0; yourself ].
	footprint := region registerSubregionContaining: (Array with: array).
	self assert: #(1 102) asArray equals: (AuthorityReturnTest
		borrowRound: 'write' of: array footprint: footprint setting: 1 changing: #writeSlot:
		attempting: [ :flag |
			Transaction atomic: [ | first |
				first := flag at: 1.
				Checkpoint reach: #attemptReadwrite.
				Checkpoint await: #givenBackwrite.
				array at: 1 put: (array at: 1) + 1 + (first * 100).
				{ first. array at: 1 } ] ]).
	self assert: 102 equals: (array at: 1).
	self assert: 2 equals: (self arrivalsAt: #attemptRead round: 'write')
]

{ #category : #tests }
AuthorityReturnTest >> testAChildThatFailsGivesItsBorrowBack [
	"The return is the failing child's settlement, not a send of return."
	| flag region array footprint var seen |
	flag := SharedStorage size: 1 initial: 0.
	region := OwnedRegion create.
	array := region allocateDuring: [ (Array new: 1) at: 1 put: 0; yourself ].
	footprint := region registerSubregionContaining: (Array with: array).
	[ TaskScope run: [ :scope |
		scope
			fork: [
				Checkpoint await: #attemptReadfailing.
				flag at: 1 put: 1.
				array at: 1 put: 1.
				Error signal: 'child' ]
			under: (BorrowRequest exclusive: footprint).
		seen := Transaction atomic: [ | first |
			first := flag at: 1.
			Checkpoint reach: #attemptReadfailing.
			AuthorityReturnTest awaitLeaseReturns: 1.
			{ first. array at: 1 } ] ] ]
		on: ScopeFailure
		do: [ :e | e return: nil ].
	self assert: #(1 1) asArray equals: seen.
	self assert: 2 equals: (self arrivalsAt: #attemptRead round: 'failing')
]

{ #category : #tests }
AuthorityReturnTest >> testACancelledChildsCleanupWritesBeforeItsBorrowComesBack [
	"A sibling's failure cancels the holder, whose cleanup writes the flag and the storage; its
	settlement returns the borrow."
	| flag region array footprint var seen |
	flag := SharedStorage size: 1 initial: 0.
	region := OwnedRegion create.
	array := region allocateDuring: [ (Array new: 1) at: 1 put: 0; yourself ].
	footprint := region registerSubregionContaining: (Array with: array).
	[ TaskScope run: [ :scope |
		scope
			fork: [
				[ Checkpoint reach: #holderWaits. Checkpoint await: #never ]
					ensure: [ flag at: 1 put: 1. array at: 1 put: 1 ] ]
			under: (BorrowRequest exclusive: footprint).
		scope fork: [ Checkpoint await: #attemptReadcancelled. Error signal: 'sibling' ].
		Checkpoint await: #holderWaits.
		seen := Transaction atomic: [ | first |
			first := flag at: 1.
			Checkpoint reach: #attemptReadcancelled.
			AuthorityReturnTest awaitLeaseReturns: 1.
			{ first. array at: 1 } ] ] ]
		on: ScopeFailure
		do: [ :e | e return: nil ].
	self assert: #(1 1) asArray equals: seen
]

{ #category : #tests }
AuthorityReturnTest >> testALeaseTreeReturnedInAnAttempt [
	"The holder lent its borrow on: the grandchild writes, and both leases return, the inner one
	first, by settlement."
	| flag region array footprint seen |
	flag := SharedStorage size: 1 initial: 0.
	region := OwnedRegion create.
	array := region allocateDuring: [ (Array new: 1) at: 1 put: 0; yourself ].
	footprint := region registerSubregionContaining: (Array with: array).
	seen := TaskScope run: [ :outer |
		outer
			fork: [ :mine |
				TaskScope run: [ :inner |
					inner
						fork: [
							Checkpoint await: #attemptReadtree.
							flag at: 1 put: 1.
							array at: 1 put: 1 ]
						under: (BorrowRequest exclusive: mine leases first footprint) ].
				nil ]
			under: (BorrowRequest exclusive: footprint delegation: #partition).
		Transaction atomic: [ | first |
			first := flag at: 1.
			Checkpoint reach: #attemptReadtree.
			AuthorityReturnTest awaitLeaseReturns: 2.
			{ first. array at: 1 } ] ].
	self assert: #(1 1) asArray equals: seen.
	self assert: 2 equals: (self arrivalsAt: #attemptRead round: 'tree')
]

{ #category : #accesses }
AuthorityReturnTest class >> childOfAChildReads: aStorage of: aFootprint [
	^ (#(1)
		parallelCollect: [ :i | self childReads: aStorage of: aFootprint ]
		under: (BorrowRequest mode: #exclusive footprint: { aFootprint } delegation: #partition assignment: #each)) first
]

{ #category : #accesses }
AuthorityReturnTest class >> childReads: aStorage of: aFootprint [
	^ (#(1)
		parallelCollect: [ :i | aStorage at: 1 ]
		under: (BorrowRequest exclusiveEach: { aFootprint })) first
]

{ #category : #accesses }
AuthorityReturnTest class >> childWrites: aStorage of: aFootprint [
	^ (#(1)
		parallelCollect: [ :i | aStorage at: 1 put: 1 ]
		under: (BorrowRequest exclusiveEach: { aFootprint })) first
]

{ #category : #accesses }
AuthorityReturnTest class >> holderReads: aStorage of: aFootprint [
	^ aStorage at: 1
]

{ #category : #accesses }
AuthorityReturnTest class >> holderWrites: aStorage of: aFootprint [
	^ aStorage at: 1 put: 1
]

{ #category : #accesses }
AuthorityReturnTest class >> readingChildReads: aStorage of: aFootprint [
	^ (#(1) parallelCollect: [ :i | aStorage at: 1 ] under: (BorrowRequest readOnly: aFootprint)) first
]

{ #category : #rounds }
AuthorityReturnTest class >> subLeaseRound: aKind attempting: aSelector [
	"The holder of an exclusive borrow of a shared storage lends it on, aKind being #exclusive: or
	#readOnly:, and begins an attempt; the sub-lease's holder sets the flag, writes the storage if it
	may, and returns it. Then the attempt performs aSelector with the storage and its footprint.
	Answers what the attempt saw: the flag and aSelector's answer."
	| control storage flag |
	control := SharedStorage managedSize: 1 initial: 0.
	storage := control readWrite.
	flag := SharedStorage size: 1 initial: 0.
	^ TaskScope run: [ :outer |
		(outer
			fork: [ :mine | | footprint |
				footprint := mine leases first footprint.
				TaskScope run: [ :inner |
					inner
						fork: [ :theirs |
							Checkpoint await: (self mark: #attemptRead round: aSelector).
							flag at: 1 put: 1.
							aKind = #exclusive: ifTrue: [ storage at: 1 put: 1 ].
							theirs leases first return.
							Checkpoint reach: (self mark: #givenBack round: aSelector) ]
						under: (BorrowRequest perform: aKind with: footprint).
					self
						attemptRound: aSelector
						flag: flag
						reading: [ self perform: aSelector with: storage with: footprint ] ] ]
			under: (BorrowRequest exclusive: control footprint delegation: #partition)) value ]
]

{ #category : #tests }
AuthorityReturnTest >> testASubLeaseOfAStorageReturnsInTheAttemptOfAClosedChild [
	"The access that meets the return is a closed child's, under a borrow within the transaction: the
	cells came back to the transaction as a whole, so the child's view needs the return as its
	parent's does. A read under an exclusive and under a read-only borrow, and a write; then a read
	of a closed child's closed child, whose borrow stands two levels under the one the cells came
	back to."
	self assertSubLeaseRound: #exclusive: attempting: #childReads:of:.
	self assertSubLeaseRound: #exclusive: attempting: #readingChildReads:of:.
	self assertSubLeaseRound: #readOnly: attempting: #childWrites:of:.
	self assertSubLeaseRound: #exclusive: attempting: #childOfAChildReads:of:
]

{ #category : #tests }
AuthorityReturnTest >> testASubLeaseOfAStorageReturnsInTheHoldersAttempt [
	"The cells the holder gets back carry no version, being its own: the return is found by its
	position. A read-only sub-lease gives back the right to write alone: an attempt that read the
	flag before it and writes the storage after it would stand on both sides of the return."
	self assertSubLeaseRound: #exclusive: attempting: #holderReads:of:.
	self assertSubLeaseRound: #readOnly: attempting: #holderWrites:of:
]

{ #category : #tests }
AuthorityReturnTest >> testAReadFromBeforeALendingDoesNotOutliveItsReturns [
	"An attempt of another process read one cell before the storage was lent and lent on; both
	holders wrote, and both borrows returned. The cells come back above every version from before
	the first of them, so the attempt cannot keep its read."
	| control storage seen |
	control := SharedStorage managedSize: 2 initial: 0.
	storage := control readWrite.
	seen := SharedStorage size: 2 initial: nil.
	Task execute: [ | pair |
		pair := AuthorityReturnTest attemptRound: 'lent' flag: storage reading: [ storage at: 2 ].
		seen at: 1 put: (pair at: 1).
		seen at: 2 put: (pair at: 2).
		Checkpoint reach: #seenLent ].
	Checkpoint await: #attemptReadlent.
	TaskScope run: [ :outer |
		outer
			fork: [ :mine |
				storage at: 1 put: 1.
				TaskScope run: [ :inner |
					inner
						fork: [ storage at: 2 put: 1 ]
						under: (BorrowRequest exclusive: mine leases first footprint) ].
				nil ]
			under: (BorrowRequest exclusive: control footprint delegation: #partition) ].
	Checkpoint reach: #givenBacklent.
	Checkpoint await: #seenLent.
	self assert: 1 equals: (seen at: 1).
	self assert: 1 equals: (seen at: 2).
	self assert: 2 equals: (self arrivalsAt: #attemptRead round: 'lent')
]

{ #category : #tests }
AuthorityReturnTest >> testCompiledAccessesTakeReturnedAuthorityUnderAViewWithTheReturn [
	"The accesses run often inside an attempt over an Array of the owner's before the round, so that
	under the JIT the round's attempt runs their compiled form (ADR-036 D.3), whose inline test of
	the barrier's cache misses like the interpreter's; without the JIT the test repeats the others."
	| own |
	own := (Array new: 2) at: 1 put: 0; at: 2 put: 0; yourself.
	#(#readSlot: #writeAndReadSlot:) do: [ :reading |
		| round |
		round := 'compiled' , reading asString.
		Transaction atomic: [ 1 to: 5000 do: [ :i | AuthorityReturnTest perform: reading with: own ] ].
		self assert: #(1 1) asArray equals: (self borrowRound: round setting: 1 reading: reading).
		self assert: 2 equals: (self arrivalsAt: #attemptRead round: round).
		self assert: 0 equals: (self arrivalsAt: #mixed round: round) ]
]
