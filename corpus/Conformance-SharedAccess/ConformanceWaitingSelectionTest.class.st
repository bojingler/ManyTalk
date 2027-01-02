"The waiting-access selection of §34.3 (§4.14.5 'Waiting accesses to the objects of a shared region', §4.14.2): inside SharedRegion
awaitAccessDuring: an access to a slot of an object of a shared region waits for the borrow that suspends it. Each test lends the
region, or a part of it, to a child (ConformanceSharedAccessCase >> lend:returning:while:), has other processes touch its objects, and lets the child return the borrow
only after it has seen them wait. A process that waits is told by RuntimeDiagnostics processes (the wait kind #access). What a waiter does is a
class-side method or a safe callable, so that it captures no test case."
Class {
	#name : #ConformanceWaitingSelectionTest,
	#superclass : #ConformanceSharedAccessCase,
	#category : 'Conformance-SharedAccess'
}

{ #category : #tasks }
ConformanceWaitingSelectionTest class >> touch: aCallable named: aString log: aLog [
	"Name the process aString. Log what aCallable signals outside a selection, and the value it has inside one."
	Processor activeProcess name: aString.
	self logEntry: (self faultOf: [ aCallable value ]) in: aLog.
	self logEntry: (SharedRegion awaitAccessDuring: [ aCallable value ]) in: aLog
]

{ #category : #tasks }
ConformanceWaitingSelectionTest class >> incrementIn: aCounter named: aString log: aLog [
	"Add 1 to slot a of aCounter in a transaction inside a selection, and log how that ended."
	Processor activeProcess name: aString.
	self logEntry: (self faultOf: [
		SharedRegion awaitAccessDuring: [ Transaction atomic: [ aCounter a: aCounter a + 1 ] ] ]) in: aLog
]

{ #category : #tasks }
ConformanceWaitingSelectionTest class >> leaveBy: aSymbol touching: anObject [
	"Leave an extent of awaitAccessDuring: in the way aSymbol names, and answer what an access to anObject, which is lent, signals
	after it."
	aSymbol == #return ifTrue: [ SharedRegion awaitAccessDuring: [ 3 ] ].
	aSymbol == #exception ifTrue: [ [ SharedRegion awaitAccessDuring: [ Error signal ] ] on: Error do: [ :e | e return: nil ] ].
	aSymbol == #nonLocalReturn ifTrue: [ self returnFromTheExtent ].
	aSymbol == #nested ifTrue: [ SharedRegion awaitAccessDuring: [ SharedRegion awaitAccessDuring: [ 3 ] ] ].
	aSymbol == #laterBlock ifTrue: [ ^ self faultOf: (SharedRegion awaitAccessDuring: [ [ anObject a ] ]) ].
	^ self faultOf: [ anObject a ]
]

{ #category : #tasks }
ConformanceWaitingSelectionTest class >> returnFromTheExtent [
	SharedRegion awaitAccessDuring: [ ^ self ]
]

{ #category : #'tests - the access' }
ConformanceWaitingSelectionTest >> testAnAccessWaitsForTheBorrowAndSeesWhatItLeft [
	<conforms: 'F-34.3-436'>
	| shared slots array bytes accesses |
	"Outside the selection each access signals, inside one it waits and is made after the return: it reads what the borrower has written. By a
	method, by reflection, and by a primitive on an indexed object, a copy among them."
	shared := SharedRegion create.
	slots := shared allocateDuring: [ ConformanceRegionSlots a: 1 b: 2 ].
	array := shared allocateDuring: [ Array with: 1 with: 2 ].
	bytes := shared allocateDuring: [ ByteBuffer new: 2 ].
	accesses := {
		[ slots a ] asSafeCallable -> 11.
		[ slots a: 5. slots a ] asSafeCallable -> 5.
		[ slots instVarAt: 2 ] asSafeCallable -> 12.
		[ slots instVarAt: 2 put: 6. slots b ] asSafeCallable -> 6.
		[ array at: 1 ] asSafeCallable -> 21.
		[ array at: 2 put: 7. array at: 2 ] asSafeCallable -> 7.
		[ array asReadOnlyCopy ] asSafeCallable -> (Array with: 21 with: 22) asReadOnlyCopy.
		[ array copy at: 2 ] asSafeCallable -> 22.
		[ array inject: 0 into: [ :sum :each | sum + each ] ] asSafeCallable -> 43.
		[ bytes at: 1 ] asSafeCallable -> 31.
		[ bytes asByteArray ] asSafeCallable -> #[31 32] }.
	accesses do: [ :access |
		| log touch expected toucher |
		log := self newLog.
		touch := access key.
		expected := access value.
		toucher := self
			lend: (BorrowRequest exclusive: shared control wholeRegionFootprint)
			returning: [ slots a: 11; b: 12. array at: 1 put: 21; at: 2 put: 22. bytes at: 1 put: 31; at: 2 put: 32 ] asSafeCallable
			while: [ :flag |
				| future |
				future := [ ConformanceWaitingSelectionTest touch: touch named: 'waiter436' log: log ] future.
				self untilWaits: 'waiter436'.
				self assert: #(#AccessSuspended) asArray equals: (self entriesOf: log).
				future ].
		toucher value.
		self assert: { #AccessSuspended. expected } equals: (self entriesOf: log) ]
]

{ #category : #'tests - the access' }
ConformanceWaitingSelectionTest >> testAWriteWaitsForAReadOnlyBorrowAndAReadDoesNot [
	<conforms: 'F-34.3-436'>
	| shared slots log writer |
	"§4.14.5: an access that no ordinary grant suspends is unaffected by the selection. The write waits, and is made once the borrow is back."
	shared := SharedRegion create.
	slots := shared allocateDuring: [ ConformanceRegionSlots a: 1 b: 2 ].
	log := self newLog.
	writer := self
		lend: (BorrowRequest readOnly: shared control wholeRegionFootprint)
		returning: [ nil ] asSafeCallable
		while: [ :flag |
			| future |
			future := [ ConformanceWaitingSelectionTest touch: [ slots a: 5. #written ] named: 'writer436' log: log ] future.
			self untilWaits: 'writer436'.
			self assert: 1 equals: (SharedRegion awaitAccessDuring: [ slots a ]).
			future ].
	writer value.
	self assert: #(#AccessSuspended #written) asArray equals: (self entriesOf: log).
	self assert: 5 equals: slots a
]

{ #category : #'tests - the extent' }
ConformanceWaitingSelectionTest >> testEveryExitRestoresTheSelection [
	<conforms: 'F-34.3-437'>
	| shared slots log cancelled |
	"After the extent an access signals again, in whatever way it was left: with an inner extent, and for a block made inside and run later too. A
	cancellation leaves it in a wait, and the cleanup outside has no selection."
	shared := SharedRegion create.
	slots := shared allocateDuring: [ ConformanceRegionSlots a: 1 b: 2 ].
	log := self newLog.
	cancelled := self
		lend: (BorrowRequest exclusive: shared control wholeRegionFootprint)
		returning: [ nil ] asSafeCallable
		while: [ :flag |
			| task |
			#(#return #exception #nonLocalReturn #nested #laterBlock) do: [ :exit |
				self assert: exit -> #AccessSuspended equals: exit -> (ConformanceWaitingSelectionTest leaveBy: exit touching: slots) ].
			task := Task execute: [
				Processor activeProcess name: 'cancelled437'.
				[ SharedRegion awaitAccessDuring: [ slots a ] ] ensure: [
					ConformanceSharedAccessCase logEntry: (ConformanceSharedAccessCase faultOf: [ slots a ]) in: log ] ].
			self untilWaits: 'cancelled437'.
			task cancel.
			self assert: task observation awaitOutcome isCancelled.
			task ].
	self assert: cancelled observation awaitOutcome isCancelled.
	self assert: #(#AccessSuspended) asArray equals: (self entriesOf: log)
]

{ #category : #fixture }
ConformanceWaitingSelectionTest >> lendEachOf: aCollection in: aSharedRegion while: aBlock [
	"The value of aBlock, which runs while each element of aCollection, an Array of aSharedRegion, is lent to a child of its own. aBlock gets a flag for
	each, and cell 1 of that has the child write ten times the element's index into the element and return the borrow."
	| flags holding |
	flags := (aCollection collect: [ :each | self newFlag ]) asReadOnlyCopy.
	holding := (aCollection collect: [ :each | self newFlag ]) asReadOnlyCopy.
	^ TaskScope run: [ :scope |
		| answer |
		1 to: aCollection size do: [ :i |
			| part flag held |
			part := aCollection at: i.
			flag := flags at: i.
			held := holding at: i.
			scope
				fork: [
					held at: 1 put: 1.
					ConformanceSharedAccessCase waitForFlag: flag.
					part at: 1 put: i * 10 ]
				under: (BorrowRequest exclusive: (aSharedRegion control registerSubregionContaining: { part })) ].
		holding do: [ :each | ConformanceSharedAccessCase waitForFlag: each ].
		answer := aBlock value: flags.
		flags do: [ :each | each at: 1 put: 1 ].
		scope join.
		answer ]
]

{ #category : #'tests - the extent' }
ConformanceWaitingSelectionTest >> testARetryRestoresTheSelectionOfTheTransactionsEntry [
	<conforms: 'F-34.3-437'>
	| shared one two answer |
	"§17.3: an attempt that waits for the first borrow in an extent begins again once that is returned, outside the extent: there the access to what
	is lent still signals, where it would wait if the selection had stayed."
	shared := SharedRegion create.
	one := shared allocateDuring: [ Array with: 1 ].
	two := shared allocateDuring: [ Array with: 2 ].
	answer := self lendEachOf: { one. two } in: shared while: [ :flags |
		| future |
		future := [
			Processor activeProcess name: 'retried437'.
			Transaction atomic: [
				| before |
				before := ConformanceSharedAccessCase faultOf: [ two at: 1 ].
				{ before. SharedRegion awaitAccessDuring: [ one at: 1 ]. ConformanceSharedAccessCase faultOf: [ two at: 1 ] } asReadOnlyCopy ] ] future.
		self untilWaits: 'retried437'.
		(flags at: 1) at: 1 put: 1.
		future value ].
	self assert: #(#AccessSuspended 10 #AccessSuspended) equals: answer asLiteralArray
]

{ #category : #'tests - children' }
ConformanceWaitingSelectionTest >> testACallbackWaitsAsItsInvokerDoesAndAFutureDoesNot [
	<conforms: 'F-34.3-438'>
	| shared slots log invoker |
	"§4.14.5 'Children': the callbacks of a parallel collection and a fork of a task scope begin with the selection of the execution that invokes them, a
	future and a turn of an actor without one."
	shared := SharedRegion create.
	slots := shared allocateDuring: [ ConformanceRegionSlots a: 1 b: 2 ].
	log := self newLog.
	invoker := self
		lend: (BorrowRequest exclusive: shared control wholeRegionFootprint)
		returning: [ slots a: 11; b: 12 ] asSafeCallable
		while: [ :flag |
			| future |
			future := [
				SharedRegion awaitAccessDuring: [
					| independent read forked |
					independent := [ ConformanceSharedAccessCase faultOf: [ slots a ] ] future value.
					ConformanceSharedAccessCase logEntry: independent in: log.
					read := #(1 2 3) parallelCollect: [ :i |
						Processor activeProcess name: 'callback438'.
						slots a + i ].
					forked := TaskScope run: [ :scope |
						| child |
						child := scope fork: [ slots b ].
						scope join.
						child value ].
					{ read asReadOnlyCopy. forked } asReadOnlyCopy ] ] future.
			self untilWaits: 'callback438'.
			future ].
	self assert: #(12 13 14) equals: (invoker value at: 1) asLiteralArray.
	self assert: 12 equals: (invoker value at: 2).
	self assert: #(#AccessSuspended) asArray equals: (self entriesOf: log)
]

{ #category : #'tests - children' }
ConformanceWaitingSelectionTest >> testAForkWaitsAsItsOwnerDoes [
	<conforms: 'F-34.3-438'>
	| shared slots log invoker |
	shared := SharedRegion create.
	slots := shared allocateDuring: [ ConformanceRegionSlots a: 1 b: 2 ].
	log := self newLog.
	invoker := self
		lend: (BorrowRequest exclusive: shared control wholeRegionFootprint)
		returning: [ slots b: 12 ] asSafeCallable
		while: [ :flag |
			| future |
			future := [
				TaskScope run: [ :scope |
					| inside outside |
					inside := SharedRegion awaitAccessDuring: [
						scope fork: [
							Processor activeProcess name: 'fork438'.
							slots b ] ].
					outside := scope fork: [ ConformanceSharedAccessCase faultOf: [ slots b ] ].
					{ inside. outside } asReadOnlyCopy do: [ :each | each ].
					scope join.
					ConformanceSharedAccessCase logEntry: outside value in: log.
					inside value ] ] future.
			self untilWaits: 'fork438'.
			future ].
	self assert: 12 equals: invoker value.
	self assert: (#(#AccessSuspended #ok) includes: (self entriesOf: log) first)
]

{ #category : #'tests - what does not wait' }
ConformanceWaitingSelectionTest >> testWhatTheSelectionDoesNotChange [
	<conforms: 'F-34.3-439'>
	| shared slots array storage owned subregion child kept |
	"An ancestor's own borrow, and the process's own, can't be returned before the access has ended; at: on a SharedStorage names an access that
	doesn't wait; what may not be shared is refused, and so is an index that isn't there; and an owner's own storage that is lent is not covered."
	shared := SharedRegion create.
	slots := shared allocateDuring: [ ConformanceRegionSlots a: 1 b: 2 ].
	array := shared allocateDuring: [ Array new: 1 ].
	storage := SharedStorage managedSize: 1 initial: 0.
	kept := storage readWrite.
	child := TaskScope run: [ :scope |
		| holder |
		holder := scope
			fork: [
				SharedRegion awaitAccessDuring: [
					| own inner |
					own := ConformanceSharedAccessCase faultOf: [ slots a: 3 ].
					inner := TaskScope run: [ :innerScope |
						| grandchild |
						grandchild := innerScope fork: [ ConformanceSharedAccessCase faultOf: [ slots a: 4 ] ].
						innerScope join.
						grandchild value ].
					{ own. inner } asReadOnlyCopy ] ]
			under: (BorrowRequest readOnly: shared control wholeRegionFootprint).
		scope join.
		holder value ].
	self assert: #(#AccessSuspended #AccessSuspended) equals: child asLiteralArray.
	self
		lend: (BorrowRequest exclusive: storage footprint)
		returning: [ nil ] asSafeCallable
		while: [ :flag |
			SharedRegion awaitAccessDuring: [
				self assert: #AccessSuspended equals: (ConformanceSharedAccessCase faultOf: [ kept at: 1 ]).
				self assert: #BoundaryViolation equals: (ConformanceSharedAccessCase faultOf: [ array at: 1 put: (Array new: 1) ]).
				self should: [ array at: 2 ] raise: SubscriptOutOfBounds ] ].
	owned := OwnedRegion create.
	subregion := owned allocateDuring: [ Array with: 1 ].
	self
		lend: (BorrowRequest exclusive: (owned registerSubregionContaining: { subregion }))
		returning: [ nil ] asSafeCallable
		while: [ :flag |
			self
				assert: #AccessSuspended
				equals: (ConformanceSharedAccessCase faultOf: [ SharedRegion awaitAccessDuring: [ subregion at: 1 ] ]) ]
]

{ #category : #'tests - cancellation' }
ConformanceWaitingSelectionTest >> testACancelledWaitLeavesTheSlotAlone [
	<conforms: 'F-34.3-440'>
	| shared slots array log tasks |
	"By a method's store and by a primitive's: the slot keeps what the borrower left, the statements after the access don't run, and the
	cleanup outside the extent runs without a selection."
	shared := SharedRegion create.
	slots := shared allocateDuring: [ ConformanceRegionSlots a: 1 b: 2 ].
	array := shared allocateDuring: [ Array with: 1 ].
	log := self newLog.
	tasks := self
		lend: (BorrowRequest exclusive: shared control wholeRegionFootprint)
		returning: [ slots a: 11. array at: 1 put: 21 ] asSafeCallable
		while: [ :flag |
			{ [ slots a: 5 ] asSafeCallable. [ array at: 1 put: 5 ] asSafeCallable } collect: [ :access |
				| task |
				task := Task execute: [
					Processor activeProcess name: 'cancelled440'.
					[ SharedRegion awaitAccessDuring: [
						access value.
						ConformanceSharedAccessCase logEntry: #goneOn in: log ] ]
							ensure: [ ConformanceSharedAccessCase logEntry: (ConformanceSharedAccessCase faultOf: [ slots a ]) in: log ] ].
				self untilWaits: 'cancelled440'.
				task cancel.
				self assert: task observation awaitOutcome isCancelled.
				task ] ].
	self assert: 2 equals: tasks size.
	self assert: #(#AccessSuspended #AccessSuspended) asArray equals: (self entriesOf: log).
	self assert: 11 equals: slots a.
	self assert: 21 equals: (array at: 1)
]

{ #category : #'tests - transactions' }
ConformanceWaitingSelectionTest >> testTwoTransactionsWaitAndBothIncrementsArePublished [
	<conforms: 'F-34.3-441'>
	| shared counter logs tasks |
	shared := SharedRegion create.
	counter := shared allocateDuring: [ ConformanceRegionSlots a: 0 b: 0 ].
	logs := { self newLog. self newLog } asReadOnlyCopy.
	tasks := self
		lend: (BorrowRequest exclusive: shared control wholeRegionFootprint)
		returning: [ counter a: 10 ] asSafeCallable
		while: [ :flag |
			| started |
			started := #(1 2) collect: [ :i |
				| log |
				log := logs at: i.
				Task execute: [ ConformanceWaitingSelectionTest incrementIn: counter named: 'increment441' , i printString log: log ] ].
			self untilWaits: 'increment4411'.
			self untilWaits: 'increment4412'.
			started ].
	tasks do: [ :each | each observation value ].
	logs do: [ :log | self assert: #(#ok) asArray equals: (self entriesOf: log) ].
	self assert: 12 equals: counter a
]

{ #category : #'tests - the order' }
ConformanceWaitingSelectionTest >> testTheAccessesToOneSlotGoOnInTheOrderInWhichTheyBeganToWait [
	| shared slots |
	"§4.14.5 'The waiting access', §4.14.2 'Waiting order': five writers of one slot, by a method and by a primitive in turn. Whoever began to wait last
	writes last, in each of thirty rounds: in any order, that would happen once in five times."
	shared := SharedRegion create.
	slots := shared allocateDuring: [ ConformanceRegionSlots a: 0 b: 0 ].
	1 to: 30 do: [ :round |
		| writers |
		writers := self
			lend: (BorrowRequest readOnly: shared control wholeRegionFootprint)
			returning: [ nil ] asSafeCallable
			while: [ :flag |
				(1 to: 5) asArray collect: [ :i |
					| name task |
					name := 'writer' , i printString.
					task := Task execute: [
						Processor activeProcess name: name.
						SharedRegion awaitAccessDuring: [
							i odd ifTrue: [ slots a: round * 10 + i ] ifFalse: [ slots instVarAt: 1 put: round * 10 + i ] ].
						i ].
					self untilWaits: name.
					task ] ].
		writers do: [ :each | each observation value ].
		self assert: round * 10 + 5 equals: slots a ]
]

{ #category : #'tests - the order' }
ConformanceWaitingSelectionTest >> testAWaitForOneSlotIsFollowedByAWaitForTheNext [
	<conforms: 'F-34.3-436'>
	| shared one two answer |
	"§4.14.5 'Limits': a wait reserves nothing, and a method that has waited for one slot may wait again for the next. Here for two parts of the region that
	two children have borrowed."
	shared := SharedRegion create.
	one := shared allocateDuring: [ Array with: 1 ].
	two := shared allocateDuring: [ Array with: 2 ].
	answer := self lendEachOf: { one. two } in: shared while: [ :flags |
		| log future |
		log := self newLog.
		future := [
			Processor activeProcess name: 'both436'.
			SharedRegion awaitAccessDuring: [
				| first |
				first := one at: 1.
				ConformanceSharedAccessCase logEntry: first in: log.
				first + (two at: 1) ] ] future.
		self untilWaits: 'both436'.
		(flags at: 1) at: 1 put: 1.
		self waitUntil: [ (self entriesOf: log) size = 1 ].
		self untilWaits: 'both436'.
		(flags at: 2) at: 1 put: 1.
		future value ].
	self assert: 30 equals: answer
]

{ #category : #'tests - the order' }
ConformanceWaitingSelectionTest >> testACancelledWaiterPassesItsTurnOnBeforeItsCleanup [
	| shared slots done first second |
	"§4.14.2 'Waiting order': an access leaves the order when cancellation is accepted for it. Two writers wait for one slot. The first is cancelled, and its
	cleanup waits until the second has written, which the second can do only if the first is no longer before it."
	shared := SharedRegion create.
	slots := shared allocateDuring: [ ConformanceRegionSlots a: 1 b: 2 ].
	done := self newFlag.
	first := SharedStorage size: 1 initial: nil.
	second := self
		lend: (BorrowRequest exclusive: shared control wholeRegionFootprint)
		returning: [ nil ] asSafeCallable
		while: [ :flag |
			| cancelled next |
			cancelled := Task execute: [
				Processor activeProcess name: 'first'.
				[ SharedRegion awaitAccessDuring: [ slots a: 5 ] ] ensure: [
					first at: 1 put: #cleaning.
					ConformanceSharedAccessCase waitForFlag: done ] ].
			self untilWaits: 'first'.
			next := Task execute: [
				Processor activeProcess name: 'second'.
				SharedRegion awaitAccessDuring: [ slots a: 6 ].
				done at: 1 put: 1 ].
			self untilWaits: 'second'.
			cancelled cancel.
			self waitUntil: [ (first at: 1) == #cleaning ].
			{ cancelled. next } ].
	(second at: 2) observation value.
	self assert: (second at: 1) observation awaitOutcome isCancelled.
	self assert: 6 equals: slots a
]

{ #category : #'tests - the access' }
ConformanceWaitingSelectionTest >> testOnlyWhoeverTouchesALentSlotWaits [
	<conforms: 'F-34.3-436'>
	| shared array middle accesses |
	"§4.14.5: an access that no grant suspends is unaffected by the selection. A range of an Array is lent: an access to a slot beside it, and a copy of slots
	beside it, don't wait, and whatever touches one of its slots does."
	shared := SharedRegion create.
	array := shared allocateDuring: [ Array with: 1 with: 2 with: 3 with: 4 ].
	middle := shared control registerRangeOf: array from: 2 length: 2.
	accesses := {
		[ array at: 1 ] asSafeCallable -> false. [ array at: 2 ] asSafeCallable -> true. [ array at: 3 put: 9 ] asSafeCallable -> true.
		[ array basicAt: 4 ] asSafeCallable -> false. [ array size ] asSafeCallable -> false. [ array copyFrom: 4 to: 4 ] asSafeCallable -> false.
		[ array copy ] asSafeCallable -> true. [ array replaceFrom: 1 to: 2 with: #(7 7) startingAt: 1 ] asSafeCallable -> true }.
	accesses do: [ :access |
		| log touch toucher |
		log := self newLog.
		touch := access key.
		toucher := self
			lend: (BorrowRequest exclusive: middle)
			returning: [ nil ] asSafeCallable
			while: [ :flag |
				| future |
				future := [
					Processor activeProcess name: 'range436'.
					SharedRegion awaitAccessDuring: [ touch value ].
					ConformanceSharedAccessCase logEntry: #made in: log ] future.
				access value
					ifTrue: [ self untilWaits: 'range436' ]
					ifFalse: [ self waitUntil: [ (self entriesOf: log) size = 1 ] ].
				self assert: (access value ifTrue: [ 0 ] ifFalse: [ 1 ]) equals: (self entriesOf: log) size.
				future ].
		toucher value.
		self assert: #(#made) asArray equals: (self entriesOf: log) ]
]

{ #category : #tasks }
ConformanceWaitingSelectionTest class >> failAbout: anObject [
	"Signal, inside a selection, a failure about anObject, which nobody handles."
	^ SharedRegion awaitAccessDuring: [ (ConformanceLentFailure about: anObject) signal: 'no such order' ]
]

{ #category : #'tests - descriptions' }
ConformanceWaitingSelectionTest >> testADescriptionDoesNotWaitAndAHandlerDoes [
	<conforms: 'F-34.3-914'>
	| region orders log handling |
	"§4.14.5 'Limits', §19.11.5: were the description to wait, this process would wait for it and never let the borrow return. Nor does the summary of an
	offer (§19.12.3) wait. A handler is code of the program, and its read waits."
	region := SharedRegion create.
	orders := region allocateDuring: [ Dictionary new ].
	orders at: 4711 put: 'pump'.
	log := self newLog.
	handling := self
		lend: (BorrowRequest exclusive: region control wholeRegionFootprint)
		returning: [ orders at: 4711 put: 'valve' ] asSafeCallable
		while: [ :flag |
			| outcome told supervised offer future |
			outcome := [ ConformanceWaitingSelectionTest failAbout: orders ] future awaitOutcome.
			self assert: outcome isFailed.
			self assert: 'no such order' equals: outcome failureDescription messageText.
			told := outcome failureDescription fieldAt: #about ifAbsent: [ nil ].
			self assert: #Dictionary equals: told className.
			self assert: told isUnreadable.
			supervised := Task executeSupervised: [
				[ ConformanceWaitingSelectionTest failAbout: orders ] withRestart: #skip offering: #() do: [ #skipped ] ].
			offer := supervised awaitOutcomeOrOffer.
			self assert: #ConformanceLentFailure equals: offer description summary className.
			offer answer: #skip.
			self assert: #skipped equals: supervised awaitOutcomeOrOffer value.
			future := [
				Processor activeProcess name: 'handler914'.
				SharedRegion awaitAccessDuring: [
					[ (ConformanceLentFailure about: orders) signal ]
						on: ConformanceLentFailure
						do: [ :failure |
							ConformanceSharedAccessCase logEntry: #handling in: log.
							failure return: (failure about at: 4711) ] ] ] future.
			self untilWaits: 'handler914'.
			self assert: #(#handling) asArray equals: (self entriesOf: log).
			future ].
	self assert: 'valve' equals: handling value.
	"Nobody has lent it now, and the description tells what it holds."
	self deny: ([ ConformanceWaitingSelectionTest failAbout: orders ] future awaitOutcome failureDescription fieldAt: #about ifAbsent: [ nil ]) isUnreadable
]

{ #category : #'tests - descriptions' }
ConformanceWaitingSelectionTest >> testADescriptionInATransactionDoesNotWait [
	<conforms: 'F-34.3-914'>
	| region orders |
	"The failure leaves the transaction, and is described as it does; the attempt ends with it. In the second case a callback of a collection fails, whose
	invocations hold an object of another region by grants of the attempt: the attempt handles that and commits. Neither is begun again, so neither has
	yielded what it holds."
	region := SharedRegion create.
	orders := region allocateDuring: [ Dictionary new ].
	self
		lend: (BorrowRequest exclusive: region control wholeRegionFootprint)
		returning: [ nil ] asSafeCallable
		while: [ :flag |
			| left told |
			left := [
				Transaction atomic: [
					Checkpoint reach: #leaving914.
					ConformanceWaitingSelectionTest failAbout: orders ] ] future awaitOutcome.
			self assert: left isFailed.
			self assert: (left failureDescription fieldAt: #about ifAbsent: [ nil ]) isUnreadable.
			self assert: 1 equals: (self arrivalsAt: #leaving914).
			told := [
				| part footprint |
				part := SharedRegion create.
				footprint := part control registerSubregionContaining: { part allocateDuring: [ Array with: 1 ] }.
				Transaction atomic: [
					Checkpoint reach: #granting914.
					[ #(1 2)
						parallelDo: [ :i | i = 2 ifTrue: [ ConformanceWaitingSelectionTest failAbout: orders ] ]
						under: (BorrowRequest readOnly: footprint).
						nil ]
							on: CollectionFailure
							do: [ :failure | failure return: (failure failures first fieldAt: #about ifAbsent: [ nil ]) isUnreadable ] ] ] future value.
			self assert: told == true.
			self assert: 1 equals: (self arrivalsAt: #granting914).
			self assert: 0 equals: (self arrivalsAt: #atomicRetrying) ]
]

{ #category : #'tests - descriptions' }
ConformanceWaitingSelectionTest >> testATransactionDoesNotJoinARefusedDescriptionToWhatCameAfter [
	| region orders other answer |
	"§3.4.1, §4.14.2: what the description couldn't read is a refusal, in an extent as outside one, and holds where the transaction is placed. Once the
	borrow has returned, the attempt can't read what the borrower wrote beside it: it begins again, and describes what it may read."
	region := SharedRegion create.
	orders := region allocateDuring: [ Dictionary new ].
	other := region allocateDuring: [ Array with: 1 ].
	answer := self
		lend: (BorrowRequest exclusive: region control wholeRegionFootprint)
		returning: [ Checkpoint await: #described. other at: 1 put: 2 ] asSafeCallable
		while: [ :flag |
			| task |
			flag at: 1 put: 1.
			task := Task execute: [
				SharedRegion awaitAccessDuring: [
					Transaction atomic: [
						| told |
						told := (FailureDescription of: (ConformanceLentFailure about: orders)) fieldAt: #about ifAbsent: [ nil ].
						Checkpoint reach: #described.
						Checkpoint await: #returned.
						{ told isUnreadable. other at: 1 } asReadOnlyCopy ] ] ].
			task ].
	Checkpoint reach: #returned.
	self assert: #(false 2) equals: answer observation value asLiteralArray
]
