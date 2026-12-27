"What a FootprintDescriptor tells, and what it holds (spec §4.11.2, §4.12.4, §7.5, §19.12.3; ADR-018's
amendment on what a descriptor holds). It crosses every boundary and stays itself, target and parts answer
the owner or manager and whoever has a live loan of the footprint, and a descriptor that somebody keeps
holds nothing of what it described once the registration or its owner has ended.

The tests of the last kind put an object of a shared region, the mark, into the storage that a registration
covers, keep the mark weakly, and collect. A task of its own is the owner that ends.

A registration doesn't end while it is lent, however deep in unions of unions (§4.13.5). A control keeps no
list of those that have ended."
Class {
	#name : #FootprintDescriptorTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #asking }
FootprintDescriptorTest class >> told: aBlock [
	"What aBlock answers, or #refused."
	^ aBlock on: OwnershipError do: [ :e | e return: #refused ]
]

{ #category : #asking }
FootprintDescriptorTest class >> tellsOf: aDescriptor [
	"What the running process is told of aDescriptor: its target, by the first element that this reads, and
	the number of its parts."
	^ {
		self told: [ aDescriptor target isNil ifTrue: [ nil ] ifFalse: [ aDescriptor target at: 1 ] ].
		self told: [ aDescriptor parts isNil ifTrue: [ nil ] ifFalse: [ aDescriptor parts size ] ] } asReadOnlyCopy
]

{ #category : #owning }
FootprintDescriptorTest class >> register: aKind holding: anObject [
	"A registered footprint of aKind whose storage holds anObject, made by the running process."
	| region holder storage |
	aKind == #storage ifTrue: [ ^ (SharedStorage managedSize: 2 initial: anObject) footprint ].
	aKind == #slots ifTrue: [ ^ (SharedStorage managedSize: 2 initial: anObject) registerRangeFrom: 1 length: 1 ].
	region := OwnedRegion create.
	holder := region allocateDuring: [ Array with: anObject with: nil ].
	aKind == #range ifTrue: [ ^ region registerRangeOf: holder from: 1 length: 2 ].
	aKind == #subregion ifTrue: [ ^ region registerSubregionContaining: { holder } ].
	aKind == #union ifTrue: [ ^ FootprintDescriptor unionOf: { region registerRangeOf: holder from: 1 length: 2 } ].
	storage := SharedRegion create.
	^ storage control registerRangeOf: (storage allocateDuring: [ Array with: anObject with: nil ]) from: 1 length: 1
]

{ #category : #owning }
FootprintDescriptorTest class >> kinds [
	^ #(range subregion union shared storage slots)
]

{ #category : #running }
FootprintDescriptorTest >> collectUntil: aBlock [
	"Whether aBlock answers true after a few collections: an owner's end is noticed after its last step."
	1 to: 20 do: [ :i |
		RuntimeDiagnostics collectGarbage.
		aBlock value ifTrue: [ ^ true ].
		Processor yield ].
	^ false
]

{ #category : #running }
FootprintDescriptorTest >> newMark [
	^ SharedRegion create allocateDuring: [ Array new: 1 ]
]

{ #category : #tests }
FootprintDescriptorTest >> testWhoIsToldWhatADescriptorCovers [
	"§4.11.2, §4.14.4, §4.15.2: the owner is told, also while the footprint is lent, and so is the borrower
	while its loan lives. A stranger is refused what would lead it to the storage: the object of a range, in
	a shared region too, the members of a subregion, a reference to a storage. A union's parts are
	descriptors again, for everybody. A range of a storage names no target to anybody."
	{
		#range -> { { 7. nil }. { #refused. nil } }.
		#subregion -> { { nil. 1 }. { nil. #refused } }.
		#union -> { { nil. 1 }. { nil. 1 } }.
		#shared -> { { 7. nil }. { #refused. nil } }.
		#storage -> { { 7. nil }. { #refused. nil } }.
		#slots -> { { nil. nil }. { nil. nil } } } do: [ :each |
		| descriptor flag told |
		descriptor := FootprintDescriptorTest register: each key holding: 7.
		self assert: { each key. each value first } equals: { each key. (FootprintDescriptorTest tellsOf: descriptor) }.
		self assert: { each key. each value last } equals: { each key. [ FootprintDescriptorTest tellsOf: descriptor ] future value }.
		flag := SharedStorage size: 2 initial: 0.
		told := TaskScope run: [ :scope |
			| child |
			child := scope
				fork: [ | answer |
					answer := FootprintDescriptorTest tellsOf: descriptor.
					flag at: 1 put: 1.
					SharedStorageLoanTest wait: flag at: 2 for: 1.
					answer ]
				under: (BorrowRequest readOnly: descriptor).
			SharedStorageLoanTest wait: flag at: 1 for: 1.
			self assert: (each value first at: 2) equals: (FootprintDescriptorTest told: [ descriptor parts isNil ifTrue: [ nil ] ifFalse: [ descriptor parts size ] ]).
			self deny: (FootprintDescriptorTest told: [ descriptor target ]) == #refused.
			flag at: 2 put: 1.
			child value ].
		self assert: { each key. each value first } equals: { each key. told } ]
]

{ #category : #tests }
FootprintDescriptorTest >> testABorrowerIsAStrangerOnceItsLoanHasReturned [
	"§4.15.5, §4.16.2: a child that gives its lease back keeps the descriptor and is told no more."
	| descriptor answers |
	descriptor := FootprintDescriptorTest register: #range holding: 7.
	answers := TaskScope run: [ :scope |
		(scope
			fork: [ :authority | | mine before |
				mine := authority leases first footprint.
				before := FootprintDescriptorTest tellsOf: mine.
				authority leases first return.
				{ mine == descriptor. before. FootprintDescriptorTest tellsOf: mine } asReadOnlyCopy ]
			under: (BorrowRequest exclusive: descriptor)) value ].
	self assert: { true. { 7. nil }. { #refused. nil } } equals: answers asArray
]

{ #category : #tests }
FootprintDescriptorTest >> testABorrowerIsAStrangerToWhatItIsNotLent [
	"§4.15.2: the holder of one range is told of it, and the holder of a union of each part, but of no
	other range of the same object. A whole region has no target to tell."
	| region buffer left both other whole answers |
	region := OwnedRegion create.
	buffer := region allocateDuring: [ Array new: 4 withAll: 7 ].
	left := region registerRangeOf: buffer from: 1 length: 2.
	both := FootprintDescriptor unionOf: { left. region registerRangeOf: buffer from: 3 length: 1 }.
	other := region registerRangeOf: buffer from: 4 length: 1.
	whole := region control wholeRegionFootprint.
	answers := TaskScope run: [ :scope |
		#(1 2) collect: [ :i |
			| lent |
			lent := i = 1 ifTrue: [ left ] ifFalse: [ both ].
			(scope
				fork: [
					({ left. both parts last. other. whole } collect: [ :each |
						(FootprintDescriptorTest told: [ each target ]) == #refused ]) asReadOnlyCopy ]
				under: (BorrowRequest readOnly: lent)) value ] ].
	self assert: { { false. true. true. false }. { false. false. true. false } } equals: answers asArray
]

{ #category : #running }
FootprintDescriptorTest >> collectionsSoFar [
	"The collections of the whole heap and, under manytalk --low-latency, of the local heaps."
	^ (RuntimeDiagnostics collections at: 1) + (RuntimeDiagnostics localSpace at: 5)
]

{ #category : #asking }
FootprintDescriptorTest class >> given: anAnswer [
	"1 if somebody was told anAnswer, 0 for nil and #refused."
	^ (anAnswer isNil or: [ anAnswer == #refused ]) ifTrue: [ 0 ] ifFalse: [ 1 ]
]

{ #category : #asking }
FootprintDescriptorTest class >> targetGivenBy: aDescriptor [
	^ aDescriptor isNil ifTrue: [ 0 ] ifFalse: [ self given: (self told: [ aDescriptor target ]) ]
]

{ #category : #asking }
FootprintDescriptorTest class >> partsGivenBy: aDescriptor [
	^ aDescriptor isNil ifTrue: [ 0 ] ifFalse: [ self given: (self told: [ aDescriptor parts ]) ]
]

{ #category : #asking }
FootprintDescriptorTest class >> askIn: aStorage takingUpAt: anIndex [
	"Ask the descriptor in the first cell of aStorage for its target and its parts until the second cell is
	set, and answer how often it told something. The cell at anIndex gets the descriptor before the first
	question, so that the owner knows it is being asked."
	| var given |
	given := 0.
	[ (aStorage at: 2) isNil ] whileTrue: [
		| descriptor |
		descriptor := aStorage at: 1.
		(aStorage at: anIndex) == descriptor ifFalse: [ aStorage at: anIndex put: descriptor ].
		given := given + (self targetGivenBy: descriptor) + (self partsGivenBy: descriptor) ].
	^ given
]

{ #category : #asking }
FootprintDescriptorTest class >> await: aDescriptor in: aStorage at: anIndex [
	"Return once the cell at anIndex holds aDescriptor, or after 100 yields: whoever should put it there may
	have no core for a while."
	100 timesRepeat: [
		(aStorage at: anIndex) == aDescriptor ifTrue: [ ^ self ].
		Processor yield ]
]

{ #category : #tests }
FootprintDescriptorTest >> testNobodyIsToldBecauseARegistrationEnds [
	"§4.11.2, §4.13.4, §4.15.2: three children have a loan of something else in the region and ask, while the
	owner registers ranges and subregions by turns and ends each registration, by unregister: or, in the
	owned region, where an object can be resized, now and then by a shrink. Whenever the end comes, they
	are refused, or told that there is nothing. Each end waits until one of the children has taken the
	descriptor up, so that it falls among the questions about it. There are 200 rounds: in the shared region
	every subregion's registration stops the world (ADR-019 J.6). Where a collection comes at every few
	allocations, the rounds end after 300 of them."
	{ OwnedRegion create. SharedRegion create } do: [ :region |
		| cells buffer other given |
		cells := SharedStorage size: 5 initial: nil.
		buffer := region allocateDuring: [ Array new: 4 withAll: 7 ].
		other := region control registerRangeOf: (region allocateDuring: [ Array new: 1 ]) from: 1 length: 1.
		given := TaskScope run: [ :scope |
			| children most var i |
			children := (1 to: 3) collect: [ :each |
				scope
					fork: [ FootprintDescriptorTest askIn: cells takingUpAt: each + 2 ]
					under: (BorrowRequest readOnly: other) ].
			most := self collectionsSoFar + 300.
			i := 0.
			[ [ i < 200 and: [ i \\ 8 > 0 or: [ self collectionsSoFar < most ] ] ] whileTrue: [
				| descriptor |
				i := i + 1.
				descriptor := i odd
					ifTrue: [ region control registerRangeOf: buffer from: 1 length: 2 ]
					ifFalse: [ region control registerSubregionContaining: { region allocateDuring: [ Array new: 1 ] } ].
				cells at: 1 put: descriptor.
				FootprintDescriptorTest await: descriptor in: cells at: i \\ 3 + 3.
				(i \\ 8 = 1 and: [ region class == OwnedRegion ])
					ifTrue: [ buffer basicResize: 1; basicResize: 4 ]
					ifFalse: [ region control unregister: descriptor ] ] ]
				ensure: [ cells at: 2 put: #end ].
			children collect: [ :each | each value ] ].
		self assert: { 0. 0. 0 } equals: given asArray ]
]

{ #category : #tests }
FootprintDescriptorTest >> testALoanOfAPartTellsNothingOfTheRest [
	"§4.11.2, §4.15.2: a loan that only overlaps a footprint does not cover it. The holder of one slot is
	refused the reference to the whole storage, and the holder of one slot of a subregion's object the
	members. The holder of the whole region is told of both what lies in it."
	| control slot region member range sub told |
	control := SharedStorage managedSize: 2 initial: 7.
	slot := control registerRangeFrom: 1 length: 1.
	region := OwnedRegion create.
	member := region allocateDuring: [ Array with: 7 with: 8 ].
	range := region registerRangeOf: member from: 1 length: 1.
	sub := region registerSubregionContaining: { member }.
	told := { slot -> control footprint. range -> sub. region control wholeRegionFootprint -> sub. region control wholeRegionFootprint -> range }
		collect: [ :each |
			| lent asked |
			lent := each key.
			asked := each value.
			TaskScope run: [ :scope |
				(scope fork: [ FootprintDescriptorTest tellsOf: asked ] under: (BorrowRequest readOnly: lent)) value ] ].
	self assert: { { #refused. nil }. { nil. #refused }. { nil. 1 }. { 7. nil } } equals: told
]

{ #category : #tests }
FootprintDescriptorTest >> testABorrowerLendsNothingOnThatHasEnded [
	"§4.13.4, §4.15.3: a child that may lend parts of its loan on names a range whose registration has ended,
	alone or in a union, and that is the reason. For one that stands and is not its own the reason is
	its authority."
	| region buffer mine ended other union reasons |
	region := OwnedRegion create.
	buffer := region allocateDuring: [ Array new: 6 withAll: 0 ].
	mine := region registerRangeOf: buffer from: 1 length: 2.
	ended := region registerRangeOf: buffer from: 3 length: 2.
	other := region registerRangeOf: buffer from: 5 length: 2.
	union := FootprintDescriptor unionOf: { mine. ended }.
	region control unregister: ended.
	reasons := TaskScope run: [ :scope |
		(scope
			fork: [
				({ ended. union. other } collect: [ :each |
					TaskScope run: [ :inner |
						[ (inner fork: [ #lent ] under: (BorrowRequest exclusive: each)) value ]
							on: Error
							do: [ :e | e return: e class name ] ] ]) asReadOnlyCopy ]
			under: (BorrowRequest exclusive: mine delegation: #partition)) value ].
	self assert: #(InvalidFootprint InvalidFootprint OwnershipError) asArray equals: reasons asArray
]

{ #category : #'tests - what is held' }
FootprintDescriptorTest >> testTheEndOfOthersTakesNothing [
	"§4.13.4, §4.14.4: owners and managers of the same kinds of registrations end, and collections retire them.
	The registrations of the running process stand: their descriptors tell what they told, and are lent."
	| descriptors before |
	descriptors := FootprintDescriptorTest kinds collect: [ :kind | FootprintDescriptorTest register: kind holding: 7 ].
	before := descriptors collect: [ :each | FootprintDescriptorTest tellsOf: each ].
	3 timesRepeat: [
		(FootprintDescriptorTest kinds collect: [ :kind |
			Task execute: [ (FootprintDescriptorTest register: kind holding: 8) isValid ] ])
			do: [ :each | each awaitOutcome ].
		RuntimeDiagnostics collectGarbage ].
	self assert: before asArray equals: (descriptors collect: [ :each | FootprintDescriptorTest tellsOf: each ]) asArray.
	descriptors do: [ :each |
		self assert: #lent equals: (TaskScope run: [ :scope | (scope fork: [ #lent ] under: (BorrowRequest exclusive: each)) value ]) ]
]

{ #category : #asking }
FootprintDescriptorTest class >> askAllIn: aStorage [
	"The same for the targets of the descriptors in every cell but the first, until the first is set."
	| var given |
	given := 0.
	[ (aStorage at: 1) isNil ] whileTrue: [
		2 to: aStorage size do: [ :i | given := given + (self targetGivenBy: (aStorage at: i)) ] ].
	^ given
]

{ #category : #tests }
FootprintDescriptorTest >> testNobodyIsToldBecauseAManagerEnds [
	"§4.11.2, §4.14.4: two children have a loan of one shared storage and ask for others, whose managers have
	ended. While a collection retires them, and after it, the children are refused, or told that there is
	nothing. There are 100 rounds with one collection each, and fewer where many others come between."
	| lent cells given |
	lent := (SharedStorage managedSize: 1 initial: 0) footprint.
	cells := SharedStorage size: 33 initial: nil.
	given := TaskScope run: [ :scope |
		| children most var i |
		children := (1 to: 2) collect: [ :each |
			scope fork: [ FootprintDescriptorTest askAllIn: cells ] under: (BorrowRequest readOnly: lent) ].
		most := self collectionsSoFar + 300.
		i := 0.
		[ [ i < 100 and: [ self collectionsSoFar < most ] ] whileTrue: [
			| managers |
			i := i + 1.
			managers := (2 to: cells size) collect: [ :k |
				Task execute: [ cells at: k put: (SharedStorage managedSize: 1 initial: 7) footprint ] ].
			managers do: [ :each | each awaitOutcome ].
			RuntimeDiagnostics collectGarbage ] ]
			ensure: [ cells at: 1 put: #end ].
		children collect: [ :each | each value ] ].
	self assert: { 0. 0 } equals: given asArray
]

{ #category : #tests }
FootprintDescriptorTest >> testEveryKindCrossesAndStaysItself [
	"§7.5: a descriptor of any kind may cross. It comes back as the same object, valid, and with its first
	slot and its length."
	FootprintDescriptorTest kinds do: [ :kind |
		| descriptor back |
		descriptor := FootprintDescriptorTest register: kind holding: 7.
		back := [ { descriptor. descriptor isValid. descriptor first. descriptor length } asReadOnlyCopy ] future value.
		self assert: back first == descriptor.
		self assert: { kind. true. descriptor first. descriptor length } equals: { kind. back at: 2. back at: 3. back at: 4 } ]
]

{ #category : #tests }
FootprintDescriptorTest >> testABorrowerLendsOnTheUnionItWasLent [
	"§4.15.2, §4.13.1: a union crosses with its parts, so a child passes it on as it got it."
	| region buffer union |
	region := OwnedRegion create.
	buffer := region allocateDuring: [ Array new: 4 withAll: 0 ].
	union := FootprintDescriptor unionOf: (region registerDisjointRanges: { { buffer. 1. 1 }. { buffer. 3. 1 } }).
	TaskScope run: [ :scope |
		scope
			fork: [ :authority | | mine |
				mine := authority leases first footprint.
				TaskScope run: [ :inner |
					(inner fork: [ mine parts last target at: 3 put: 3 ] under: (BorrowRequest exclusive: mine)) value ] ]
			under: (BorrowRequest exclusive: union delegation: #partition).
		scope join ].
	self assert: #(0 0 3 0) asArray equals: buffer
]

{ #category : #lending }
FootprintDescriptorTest class >> hold: someFlags [
	"A borrower's body: says that it has begun, and goes on until it is let go."
	someFlags at: 1 put: true.
	[ someFlags at: 2 ] whileFalse: [ Processor yield ]
]

{ #category : #lending }
FootprintDescriptorTest class >> while: aFootprint isLentFrom: aWholeOrNil do: aBlock [
	"What aBlock answers while a child has borrowed aFootprint exclusively. With aWholeOrNil, a child has
	borrowed that, and has lent aFootprint on to a child of its own."
	| flags |
	flags := SharedStorage size: 2 initial: false.
	^ TaskScope run: [ :scope |
		aWholeOrNil isNil
			ifTrue: [ scope fork: [ FootprintDescriptorTest hold: flags ] under: (BorrowRequest exclusive: aFootprint) ]
			ifFalse: [
				scope
					fork: [
						TaskScope run: [ :inner |
							inner fork: [ FootprintDescriptorTest hold: flags ] under: (BorrowRequest exclusive: aFootprint).
							inner join.
							#returned ] ]
					under: (BorrowRequest exclusive: aWholeOrNil delegation: #partition) ].
		[ flags at: 1 ] whileFalse: [ Processor yield ].
		aBlock ensure: [ flags at: 2 put: true ] ]
]

{ #category : #lending }
FootprintDescriptorTest class >> registrationsOf: aKind [
	"{ the control. the footprint of the whole. a registration of aKind. an empty one beside it }"
	| region control object |
	aKind == #slots ifTrue: [ | cells |
		cells := SharedStorage managedSize: 4 initial: 0.
		^ { cells. cells footprint. cells registerRangeFrom: 2 length: 2. cells registerRangeFrom: 1 length: 0 } ].
	region := (aKind == #range or: [ aKind == #subregion ]) ifTrue: [ OwnedRegion create ] ifFalse: [ SharedRegion create ].
	control := region control.
	object := region allocateDuring: [ Array new: 4 ].
	^ (aKind == #range or: [ aKind == #sharedRange ])
		ifTrue: [ { control. control wholeRegionFootprint. control registerRangeOf: object from: 2 length: 2. control registerRangeOf: object from: 1 length: 0 } ]
		ifFalse: [ { control. control wholeRegionFootprint. control registerSubregionContaining: { object }. control registerSubregionContaining: #() } ]
]

{ #category : #tests }
FootprintDescriptorTest >> testWhatIsLentInAUnionOfUnionsStaysRegistered [
	"§4.13.5, §4.13.4: unregister: ends no registration that a live loan depends on, through one to four
	unions, one in the other, and neither one that is empty. The same when the loan is a child's own to a
	child of its own. After the return both registrations are ended by the same messages."
	#(range subregion sharedRange sharedSubregion slots) do: [ :kind |
		1 to: 4 do: [ :depth |
			#(false true) do: [ :lentOn | | made control lent union attempts |
				made := FootprintDescriptorTest registrationsOf: kind.
				control := made at: 1.
				lent := { made at: 3. made at: 4 }.
				union := (2 to: depth)
					inject: (FootprintDescriptor unionOf: lent)
					into: [ :inner :each | FootprintDescriptor unionOf: { inner } ].
				attempts := FootprintDescriptorTest
					while: union
					isLentFrom: (lentOn ifTrue: [ made at: 2 ] ifFalse: [ nil ])
					do: [
						lent collect: [ :each |
							[ control unregister: each. #ended ] on: Error do: [ :e | e return: e class name ] ] ].
				self
					assert: #(BorrowConflict BorrowConflict) asArray = attempts asArray
					description: kind , ' in ' , depth printString , ' unions, lent on ' , lentOn printString , ': ' , attempts printString.
				self assert: union isValid.
				lent do: [ :each | control unregister: each ].
				self deny: (lent anySatisfy: [ :each | each isValid ]).
				self deny: union isValid ] ] ]
]

{ #category : #tests }
FootprintDescriptorTest >> testTheEndOfARegistrationTakesItsTarget [
	"§4.13.4, §4.13.5: after unregister: a descriptor names nothing more, to its owner either. A shrink ends
	the ranges that it cuts and leaves the others."
	| region buffer low high sub |
	region := OwnedRegion create.
	buffer := region allocateDuring: [ Array new: 4 withAll: 7 ].
	low := region registerRangeOf: buffer from: 1 length: 2.
	high := region registerRangeOf: buffer from: 3 length: 2.
	buffer basicResize: 2.
	self assert: { true. false } equals: { low isValid. high isValid }.
	self assert: low target == buffer.
	self assert: high target isNil.
	sub := region registerSubregionContaining: { region allocateDuring: [ Array new: 1 ] }.
	self assert: 1 equals: sub parts size.
	region control unregister: low; unregister: sub.
	self assert: { nil. nil } equals: { low target. sub parts }.
	self assert: { 1. 2 } equals: { low first. low length }
]

{ #category : #'tests - what is held' }
FootprintDescriptorTest >> testARegistrationHoldsItsStorageForWhoeverKeepsOnlyTheDescriptor [
	"§4.13.4: the owner keeps nothing but the descriptor, and collections come and go. The registration
	stands, so target and parts answer, and a loan is lent."
	FootprintDescriptorTest kinds do: [ :kind |
		| descriptor before |
		descriptor := FootprintDescriptorTest register: kind holding: 7.
		before := FootprintDescriptorTest tellsOf: descriptor.
		5 timesRepeat: [ RuntimeDiagnostics collectGarbage ].
		self assert: { kind. before } equals: { kind. FootprintDescriptorTest tellsOf: descriptor }.
		self assert: { kind. #lent } equals: { kind. TaskScope run: [ :scope | (scope fork: [ #lent ] under: (BorrowRequest exclusive: descriptor)) value ] } ]
]

{ #category : #'tests - what is held' }
FootprintDescriptorTest >> testNobodyHoldsWhatHasBeenUnregistered [
	"§4.12.4: an unregistered descriptor that is kept holds nothing. The mark that only the described
	storage held is cleared by a collection."
	| descriptors weak |
	descriptors := OrderedCollection new.
	weak := WeakArray withAll: ((1 to: 3) collect: [ :i |
		| mark |
		mark := self newMark.
		descriptors addAll: (self registerAndUnregister: i holding: mark).
		mark ]).
	self assert: (self collectUntil: [ weak allSatisfy: [ :each | each isNil ] ]).
	self assert: (descriptors noneSatisfy: [ :each | each isValid ])
]

{ #category : #'tests - what is held' }
FootprintDescriptorTest >> registerAndUnregister: anInteger holding: anObject [
	"The descriptors of footprints that were registered over storage with anObject, and are no more: a
	range and a subregion of a region of the process, or a range of a shared region."
	| region holder descriptor |
	region := anInteger = 3 ifTrue: [ SharedRegion create ] ifFalse: [ OwnedRegion create ].
	holder := region allocateDuring: [ Array with: anObject ].
	descriptor := anInteger = 2
		ifTrue: [ region control registerSubregionContaining: { holder } ]
		ifFalse: [ region control registerRangeOf: holder from: 1 length: 1 ].
	region control unregister: descriptor.
	^ { descriptor }
]

{ #category : #owning }
FootprintDescriptorTest class >> registerAndUnregister: aKind times: anInteger on: aControl over: anObject noting: aWeakArray [
	"Register a footprint of aKind over anObject, or in the storage of aControl, and end it, anInteger
	times. aWeakArray gets the descriptors."
	1 to: anInteger do: [ :i | | each |
		each := aKind == #slots
			ifTrue: [ aControl registerRangeFrom: 4 length: 1 ]
			ifFalse: [
				aKind == #range
					ifTrue: [ aControl registerRangeOf: anObject from: 1 length: 1 ]
					ifFalse: [ aControl registerSubregionContaining: { anObject } ] ].
		aControl unregister: each.
		aWeakArray at: i put: each ]
]

{ #category : #'tests - what is held' }
FootprintDescriptorTest >> testAControlForgetsTheRegistrationsThatHaveEnded [
	"§4.13.1, §4.13.5: a control has a list of its registrations. After a thousand that have ended it holds
	a handful of those, whatever they were of, and a collection takes the rest. What is valid stays, in the
	order in which it was registered. A union keeps its parts, one that has ended too."
	#(range subregion slots) do: [ :kind |
		(kind == #slots
			ifTrue: [ { SharedStorage managedSize: 4 initial: 0 } ]
			ifFalse: [ { OwnedRegion create. SharedRegion create } ]) do: [ :made |
				self controlOf: made forgets: kind ] ]
]

{ #category : #running }
FootprintDescriptorTest >> controlOf: aRegionOrStorage forgets: aKind [
	| control object first second third union ended descriptors held |
	control := aKind == #slots ifTrue: [ aRegionOrStorage ] ifFalse: [ aRegionOrStorage control ].
	object := aKind == #slots ifFalse: [ aRegionOrStorage allocateDuring: [ Array new: 2 ] ].
	first := self rangeIn: aRegionOrStorage at: 1.
	ended := self rangeIn: aRegionOrStorage at: 2.
	union := FootprintDescriptor unionOf: { first. ended }.
	control unregister: ended.
	second := self rangeIn: aRegionOrStorage at: 2.
	descriptors := WeakArray new: 1000.
	FootprintDescriptorTest registerAndUnregister: aKind times: 500 on: control over: object noting: descriptors.
	third := self rangeIn: aRegionOrStorage at: 3.
	FootprintDescriptorTest registerAndUnregister: aKind times: 1000 on: control over: object noting: descriptors.
	3 timesRepeat: [ RuntimeDiagnostics collectGarbage. Processor yield ].
	held := (1 to: 1000) count: [ :i | (descriptors at: i) notNil ].
	self assert: held <= 10.
	self assert: { first. second. third } equals: control registeredFootprints.
	self assert: (union parts at: 2) == ended.
	self deny: union isValid.
	self should: [ control unregister: ended ] raise: InvalidFootprint.
	{ second. first. third } do: [ :each | control unregister: each ].
	self assert: control registeredFootprints isEmpty
]

{ #category : #running }
FootprintDescriptorTest >> rangeIn: aRegionOrStorage at: anInteger [
	"A new range of one slot: slot anInteger of a storage, or the first one of a new Array in a region."
	(aRegionOrStorage isKindOf: SharedStorageControl) ifTrue: [ ^ aRegionOrStorage registerRangeFrom: anInteger length: 1 ].
	^ aRegionOrStorage control
		registerRangeOf: (aRegionOrStorage allocateDuring: [ Array new: 1 ])
		from: 1
		length: 1
]

{ #category : #'tests - what is held' }
FootprintDescriptorTest >> testNobodyHoldsWhatAnEndedOwnerHadRegistered [
	"§4.12.4, §19.12.3: the owner registers and ends, and another process keeps the descriptor. While the
	owner lives, the storage is its own to hold; after its end a collection takes the mark, for a
	storage too, whose manager it was."
	(FootprintDescriptorTest kinds copyWithout: #shared) do: [ :kind |
		| cells owner weak |
		cells := SharedStorage size: 3 initial: nil.
		owner := Task execute: [ FootprintDescriptorTest own: kind until: 3 in: cells ].
		weak := self markIn: cells.
		self assert: (cells at: 1) isValid.
		RuntimeDiagnostics collectGarbage.
		self deny: weak first isNil.
		cells at: 3 put: #end.
		owner awaitOutcome.
		self assert: { kind. true } equals: { kind. self collectUntil: [ weak first isNil ] }.
		self assert: (cells at: 1) target isNil ]
]

{ #category : #'tests - what is held' }
FootprintDescriptorTest >> testNobodyHoldsWhatAnEndedActorHadRegistered [
	"The same for an actor, whose registrations last from turn to turn until it has ended."
	(FootprintDescriptorTest kinds copyWithout: #shared) do: [ :kind |
		| cells control weak |
		cells := SharedStorage size: 2 initial: nil.
		control := Actor spawn: SharedStorageManagerFixture.
		(control reference request: #register:in: with: kind with: cells) value.
		weak := self markIn: cells.
		RuntimeDiagnostics collectGarbage.
		self deny: weak first isNil.
		self assert: (cells at: 1) isValid.
		control close.
		self assert: { kind. true } equals: { kind. self collectUntil: [ weak first isNil ] }.
		self assert: (cells at: 1) target isNil ]
]

{ #category : #'tests - what is held' }
FootprintDescriptorTest >> markIn: aStorage [
	"The mark that an owner has put into the second cell of aStorage, held weakly, and there no more."
	| weak |
	[ (aStorage at: 2) isNil ] whileTrue: [ Processor yield ].
	weak := WeakArray with: (aStorage at: 2).
	aStorage at: 2 put: nil.
	^ weak
]

{ #category : #owning }
FootprintDescriptorTest class >> own: aKind until: anInteger in: aStorage [
	"An owner: register a footprint and end when the cell anInteger of aStorage is set."
	self register: aKind markedIn: aStorage.
	[ (aStorage at: anInteger) isNil ] whileTrue: [ Processor yield ]
]

{ #category : #owning }
FootprintDescriptorTest class >> register: aKind markedIn: aStorage [
	"Register a footprint of aKind over storage with a new mark, put the descriptor and the mark into the
	first two cells of aStorage, and answer the descriptor."
	| mark |
	mark := SharedRegion create allocateDuring: [ Array new: 1 ].
	aStorage at: 1 put: (self register: aKind holding: mark).
	aStorage at: 2 put: mark.
	^ aStorage at: 1
]

{ #category : #tests }
FootprintDescriptorTest >> testADescriptorIsNoReferenceIntoATransferUnit [
	"§4.17.4, §4.12.4: a descriptor that somebody has kept of a region's range refuses no transfer of the
	region. Its new owner is told what it covers, and the producer no more. A descriptor within a unit does
	not bring the storage that it describes along."
	| descriptor other receiver root |
	descriptor := SharedStorage size: 1 initial: nil.
	other := FootprintDescriptorTest register: #range holding: 9.
	receiver := TransferReceiver new.
	[ | region payload |
		region := OwnedRegion create.
		payload := region allocateDuring: [ Array with: 7 with: other ].
		descriptor at: 1 put: (region control registerRangeOf: payload from: 1 length: 1).
		TransferResult root: payload unit: (TransferUnit define: region) ] futureTransferTo: receiver.
	root := receiver claim.
	self assert: 7 equals: (root at: 1).
	self assert: (root at: 2) == other.
	self assert: (descriptor at: 1) target == root.
	self assert: 9 equals: (other target at: 1).
	self assert: { #refused. nil } equals: [ FootprintDescriptorTest tellsOf: (descriptor at: 1) ] future value
]
