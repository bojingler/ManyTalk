"The waiting allocation of §34.3 (§4.14.5 'Waiting allocation', §4.12.2) and the field-for-field copy that waits (§28.2, the four steps): inside
SharedRegion awaitAccessDuring: an allocation into a shared region that a borrow of the whole region excludes waits until the borrow is
returned. As in ConformanceWaitingSelectionTest each test lends the region to a child, which returns it once the test has seen the others wait.

F-34.3-610 speaks of an enumeration of instances, too, which ManyTalk does not provide (§28.4; ConformanceCopyTest says so of its rows). Shown is
what a program can observe: no object is answered, and the receiver and the destination are as they were.

slots is an object of the shared region source, which the copies read. target is the shared region into which they go, and made a cell for them."
Class {
	#name : #ConformanceWaitingAllocationTest,
	#superclass : #ConformanceSharedAccessCase,
	#instVars : [ 'source', 'slots', 'target', 'made' ],
	#category : 'Conformance-SharedAccess'
}

{ #category : #tasks }
ConformanceWaitingAllocationTest class >> allocate: aCallable named: aString lentAgain: aFlag log: aLog [
	"Name the process aString, and log what aCallable, which allocates, signals or answers: outside a selection, inside one, and, once aFlag says
	that the region is lent again, after the extent."
	Processor activeProcess name: aString.
	self logEntry: (self faultOf: aCallable) in: aLog.
	self logEntry: (SharedRegion awaitAccessDuring: [ aCallable value ]) in: aLog.
	self waitForFlag: aFlag.
	self logEntry: (self faultOf: aCallable) in: aLog
]

{ #category : #tasks }
ConformanceWaitingAllocationTest class >> copy: aSlots into: aSharedRegion named: aString made: aCell [
	"Copy aSlots while aSharedRegion is selected, inside a selection, and put the copy into aCell."
	Processor activeProcess name: aString.
	SharedRegion awaitAccessDuring: [ aSharedRegion allocateDuring: [ aCell at: 1 put: aSlots shallowCopy ] ]
]

{ #category : #tasks }
ConformanceWaitingAllocationTest class >> outsideOf: aSharedRegion [
	"What a cleanup outside both extents finds: whether a domain is selected, whether an object of its own goes into a shared region, what an
	allocation into aSharedRegion, which is lent, signals, and what a copy of another object holds, for nothing may be left of the one that waited."
	^ {
		AllocationDomain current isNil.
		(Array new: 1) basicIsShared.
		self faultOf: [ aSharedRegion allocateDuring: [ Array new: 1 ] ].
		(ConformanceRegionSlots a: 5 b: 6) shallowCopy a } asReadOnlyCopy
]

{ #category : #running }
ConformanceWaitingAllocationTest >> setUp [
	super setUp.
	source := SharedRegion create.
	slots := source allocateDuring: [ ConformanceRegionSlots a: 1 b: 2 ].
	target := SharedRegion create.
	made := SharedStorage size: 1 initial: nil
]

{ #category : #waiting }
ConformanceWaitingAllocationTest >> wholeOf: aSharedRegion [
	^ BorrowRequest exclusive: aSharedRegion control wholeRegionFootprint
]

{ #category : #waiting }
ConformanceWaitingAllocationTest >> whileCopying: aStart returning: aCallable do: aBlock [
	"source is lent, and aStart answers a task that copies slots into target and is named copier: it waits to read. Then target is lent as well, and
	source returned by a child that evaluates aCallable before. Evaluate aBlock while target is lent, once the task waits at its acceptance. Answers
	the task, which goes on after that."
	^ self lend: (self wholeOf: source) returning: aCallable while: [ :flag |
		| task |
		task := aStart value.
		self untilWaits: 'copier'.
		self lend: (self wholeOf: target) returning: [ nil ] asSafeCallable while: [ :unused |
			flag at: 1 put: 1.
			self waitUntil: [ (ConformanceSharedAccessCase faultOf: [ slots a ]) == #ok ].
			self untilWaits: 'copier'.
			aBlock value: task ].
		task ]
]

{ #category : #'tests - the allocation' }
ConformanceWaitingAllocationTest >> testAnAllocationWaitsForTheBorrowAndAllocates [
	<conforms: 'F-34.3-442'>
	"By new, by a constructor that allocates itself, by a brace array and a stream, and by a copy. Outside the extent each signals, before it
	and after it."
	| region original |
	region := target.
	original := slots.
	{
		[ region allocateDuring: [ ConformanceRegionSlots new ] ] asSafeCallable.
		[ region allocateDuring: [ Array new: 3 ] ] asSafeCallable.
		[ region allocateDuring: [ OrderedCollection new ] ] asSafeCallable.
		[ region allocateDuring: [ { 1. 2 } ] ] asSafeCallable.
		[ region allocateDuring: [ WriteStream on: (String new: 0) ] ] asSafeCallable.
		[ region allocateDuring: [ original shallowCopy ] ] asSafeCallable
	} doWithIndex: [ :allocation :i |
		| log lentAgain waiter entries |
		log := self newLog.
		lentAgain := self newFlag.
		waiter := self lend: (self wholeOf: region) returning: [ nil ] asSafeCallable while: [ :flag |
			| future |
			future := [ ConformanceWaitingAllocationTest allocate: allocation named: 'waiter442' lentAgain: lentAgain log: log ] future.
			self untilWaits: 'waiter442'.
			self assert: #(#AccessSuspended) asArray equals: (self entriesOf: log).
			future ].
		self waitUntil: [ (log at: 1) = 2 ].
		self lend: (self wholeOf: region) returning: [ nil ] asSafeCallable while: [ :flag |
			lentAgain at: 1 put: 1.
			waiter value ].
		entries := self entriesOf: log.
		self assert: i -> 3 equals: i -> entries size.
		self assert: i -> true equals: i -> (entries at: 2) basicIsShared.
		self assert: i -> #AccessSuspended equals: i -> (entries at: 3) ]
]

{ #category : #'tests - the allocation' }
ConformanceWaitingAllocationTest >> testWhatDoesNotWait [
	<conforms: 'F-34.3-443'>
	"The process's own borrow and an ancestor's can't be returned before the allocation has ended. What an owner has lent isn't covered. And what a
	process runs on lies in its working domain, which no grant excludes: were one of these to wait, the test would never end."
	| region owned var seen |
	region := target.
	seen := TaskScope run: [ :scope |
		| reader |
		reader := scope
			fork: [
				SharedRegion awaitAccessDuring: [
					| own inner |
					own := ConformanceSharedAccessCase faultOf: [ region allocateDuring: [ Array new: 1 ] ].
					inner := TaskScope run: [ :innerScope |
						| child |
						child := innerScope fork: [
							ConformanceSharedAccessCase faultOf: [ region allocateDuring: [ Array new: 1 ] ] ].
						innerScope join.
						child value ].
					{ own. inner } asReadOnlyCopy ] ]
			under: (BorrowRequest readOnly: region control wholeRegionFootprint).
		scope join.
		reader value ].
	self assert: #(#AccessSuspended #AccessSuspended) equals: seen asLiteralArray.
	seen := TaskScope run: [ :scope |
		| writer |
		writer := scope
			fork: [
				SharedRegion awaitAccessDuring: [
					TaskScope run: [ :innerScope |
						| child own |
						own := ConformanceSharedAccessCase faultOf: [ region allocateDuring: [ Array new: 1 ] ].
						child := innerScope fork: [
							ConformanceSharedAccessCase faultOf: [ region allocateDuring: [ Array new: 1 ] ] ].
						innerScope join.
						{ own. child value } asReadOnlyCopy ] ] ]
			under: (self wholeOf: region).
		scope join.
		writer value ].
	self assert: #(#ok #AccessSuspended) equals: seen asLiteralArray.
	owned := OwnedRegion create.
	self lend: (BorrowRequest exclusive: owned control wholeRegionFootprint) returning: [ nil ] asSafeCallable while: [ :flag |
		self
			assert: #AccessSuspended
			equals: (ConformanceSharedAccessCase faultOf: [
				SharedRegion awaitAccessDuring: [ owned allocateDuring: [ Array new: 1 ] ] ]) ].
	self lend: (self wholeOf: region) returning: [ nil ] asSafeCallable while: [ :flag |
		SharedRegion awaitAccessDuring: [
			region allocateDuring: [
				| one block failure |
				one := 1.
				block := [ :each | each + one ].
				failure := Error new messageText: 'made here'; yourself.
				self assert: 3 equals: (block value: 2).
				self deny: failure basicIsShared.
				self assert: 'made here' equals: ([ failure signal ] on: Error do: [ :e | e return: e messageText ]).
				self assert: #ZeroDivide equals: ([ 1 / 0 ] on: ZeroDivide do: [ :e | e return: e class name asSymbol ]).
				self deny: AllocationDomain admitsAllocation ] ] ]
]

{ #category : #'tests - the allocation' }
ConformanceWaitingAllocationTest >> testACancelledAllocationIsNotMade [
	<conforms: 'F-34.3-444'>
	| region cell log task |
	region := target.
	cell := made.
	log := self newLog.
	task := self lend: (self wholeOf: region) returning: [ nil ] asSafeCallable while: [ :flag |
		| waiting |
		waiting := Task execute: [
			Processor activeProcess name: 'cancelled444'.
			[ SharedRegion awaitAccessDuring: [ region allocateDuring: [ cell at: 1 put: (Array new: 1) ] ] ] ensure: [
				ConformanceSharedAccessCase logEntry: (ConformanceWaitingAllocationTest outsideOf: region) in: log ] ].
		self untilWaits: 'cancelled444'.
		waiting cancel.
		self assert: waiting observation awaitOutcome isCancelled.
		waiting ].
	self assert: task observation awaitOutcome isCancelled.
	self assert: #(true false #AccessSuspended 5) equals: (self entriesOf: log) first asLiteralArray.
	self assert: (cell at: 1) isNil
]

{ #category : #'tests - the allocation' }
ConformanceWaitingAllocationTest >> testAnAllocationInATransactionWaits [
	<conforms: 'F-34.3-445'>
	| region cell task |
	region := target.
	cell := made.
	task := self lend: (self wholeOf: region) returning: [ nil ] asSafeCallable while: [ :flag |
		| waiting |
		waiting := Task execute: [
			Processor activeProcess name: 'transaction445'.
			SharedRegion awaitAccessDuring: [
				Transaction atomic: [ region allocateDuring: [ cell at: 1 put: (Array with: 7) ] ] ].
			#committed ].
		self untilWaits: 'transaction445'.
		self assert: (cell at: 1) isNil.
		waiting ].
	self assert: #committed equals: task observation value.
	self assert: (cell at: 1) basicIsShared.
	self assert: 7 equals: ((cell at: 1) at: 1)
]

{ #category : #'tests - the copy' }
ConformanceWaitingAllocationTest >> testACopyOfWhatIsLent [
	<conforms: 'F-34.3-610'>
	"No shared region is selected: the copy would be the process's own."
	| original cell task |
	original := slots.
	cell := made.
	task := self lend: (self wholeOf: source) returning: [ nil ] asSafeCallable while: [ :flag |
		| waiting |
		self assert: #AccessSuspended equals: (ConformanceSharedAccessCase faultOf: [ original shallowCopy ]).
		waiting := Task execute: [
			Processor activeProcess name: 'copier'.
			SharedRegion awaitAccessDuring: [
				original shallowCopy.
				cell at: 1 put: #answered ] ].
		self untilWaits: 'copier'.
		waiting cancel.
		self assert: waiting observation awaitOutcome isCancelled.
		waiting ].
	self assert: task observation awaitOutcome isCancelled.
	self assert: (cell at: 1) isNil.
	self assert: 1 equals: original a
]

{ #category : #'tests - the copy' }
ConformanceWaitingAllocationTest >> testASealedDestinationRefusesACopyBeforeItReads [
	<conforms: 'F-34.3-611'>
	"Were a field read first, the copy would wait for the borrow, and the test would never end."
	| region unit refusal |
	region := OwnedRegion create.
	region allocateDuring: [ Array new: 1 ].
	unit := TransferUnit define: region.
	refusal := self lend: (self wholeOf: source) returning: [ nil ] asSafeCallable while: [ :flag |
		SharedRegion awaitAccessDuring: [
			region allocateDuring: [ [ slots shallowCopy. nil ] on: RegionSealed do: [ :e | e return: e class name asSymbol ] ] ] ].
	self assert: #RegionSealed equals: refusal.
	unit unseal.
	self deny: (region allocateDuring: [ slots shallowCopy ]) basicIsShared
]

{ #category : #'tests - the copy' }
ConformanceWaitingAllocationTest >> testACopyWaitsToReadAndThenToBeAccepted [
	<conforms: 'F-34.3-612'>
	"§28.2, 'The destination at the acceptance'. While it waits there, others write what it has read, and a collection passes: it answers what it
	read."
	| original region cell task copy |
	original := slots.
	region := target.
	cell := made.
	task := self
		whileCopying: [ Task execute: [ ConformanceWaitingAllocationTest copy: original into: region named: 'copier' made: cell ] ]
		returning: [ original a: 11 ] asSafeCallable
		do: [ :copier |
			self assert: copier observation isPending.
			self assert: (cell at: 1) isNil.
			original a: 99.
			RuntimeDiagnostics collectGarbage.
			self assert: copier observation isPending ].
	task observation value.
	copy := cell at: 1.
	self deny: copy == original.
	self assert: copy class == ConformanceRegionSlots.
	self assert: copy basicIsShared.
	self assert: { 11. 2 } equals: { copy a. copy b }.
	self assert: 99 equals: original a
]

{ #category : #'tests - the copy' }
ConformanceWaitingAllocationTest >> testACopyKeepsItsTurnToReadWhereItsDestinationIsLentMeanwhile [
	<conforms: 'F-34.3-612'>
	"§4.14.2 'Waiting order': the copy waits for the variable first, and a writer behind it. The copy reads what the borrower has left and not what the
	writer writes, and the writer doesn't wait for the region into which the copy goes."
	| original region cell task var writer |
	original := slots.
	region := target.
	cell := made.
	writer := nil.
	task := self
		whileCopying: [
			| copier |
			copier := Task execute: [ ConformanceWaitingAllocationTest copy: original into: region named: 'copier' made: cell ].
			self untilWaits: 'copier'.
			writer := Task execute: [
				Processor activeProcess name: 'writer'.
				SharedRegion awaitAccessDuring: [ original a: 22 ] ].
			self untilWaits: 'writer'.
			copier ]
		returning: [ original a: 11 ] asSafeCallable
		do: [ :copier |
			writer observation value.
			self assert: 22 equals: original a.
			self assert: copier observation isPending ].
	task observation value.
	self assert: 11 equals: (cell at: 1) a
]

{ #category : #'tests - the copy' }
ConformanceWaitingAllocationTest >> testACopyCancelledAtItsAcceptance [
	<conforms: 'F-34.3-613'>
	| original region cell log task |
	original := slots.
	region := target.
	cell := made.
	log := self newLog.
	task := self
		whileCopying: [
			Task execute: [
				[ ConformanceWaitingAllocationTest copy: original into: region named: 'copier' made: cell ] ensure: [
					ConformanceSharedAccessCase logEntry: (ConformanceWaitingAllocationTest outsideOf: region) in: log ] ] ]
		returning: [ nil ] asSafeCallable
		do: [ :copier |
			copier cancel.
			self assert: copier observation awaitOutcome isCancelled ].
	self assert: task observation awaitOutcome isCancelled.
	self assert: #(true false #AccessSuspended 5) equals: (self entriesOf: log) first asLiteralArray.
	self assert: (cell at: 1) isNil.
	self assert: 1 equals: original a
]

{ #category : #'tests - the copy' }
ConformanceWaitingAllocationTest >> testACopyInATransactionWaits [
	<conforms: 'F-34.3-614'>
	| original region cell task |
	original := slots.
	region := target.
	cell := made.
	task := self
		whileCopying: [
			Task execute: [
				Processor activeProcess name: 'copier'.
				SharedRegion awaitAccessDuring: [
					Transaction atomic: [ region allocateDuring: [ cell at: 1 put: original shallowCopy ] ] ].
				#committed ] ]
		returning: [ original a: 11 ] asSafeCallable
		do: [ :copier |
			self assert: copier observation isPending.
			self assert: (cell at: 1) isNil ].
	self assert: #committed equals: task observation value.
	self assert: (cell at: 1) basicIsShared.
	self assert: { 11. 2 } equals: { (cell at: 1) a. (cell at: 1) b }
]

{ #category : #'tests - the copy' }
ConformanceWaitingAllocationTest >> testACopyWhoseMethodChangesWhileItWaits [
	"The send that waited is made again, and finds the new method, which copies another object. Nothing of the first copy is left for that one."
	| original region cell var task |
	slots := source allocateDuring: [ ConformanceCopiedOtherwise a: 1 b: (ConformanceRegionSlots a: 3 b: 4) ].
	original := slots.
	region := target.
	cell := made.
	[
		task := self
			whileCopying: [ Task execute: [ ConformanceWaitingAllocationTest copy: original into: region named: 'copier' made: cell ] ]
			returning: [ nil ] asSafeCallable
			do: [ :copier |
				ConformanceCopiedOtherwise
					addSelector: #shallowCopy
					withMethod: (Compiler compile: 'shallowCopy ^ b shallowCopy' in: ConformanceCopiedOtherwise classified: #probes) ].
		task observation value ]
			ensure: [ ConformanceCopiedOtherwise removeSelector: #shallowCopy ].
	self assert: (cell at: 1) class == ConformanceRegionSlots.
	self assert: { 3. 4 } equals: { (cell at: 1) a. (cell at: 1) b }
]
