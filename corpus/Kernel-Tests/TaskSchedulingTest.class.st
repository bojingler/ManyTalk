"The scheduling permission of a Task and the pool designators of Task execute:on: (spec §6.2,
§6.6, §8.11.6, §27.2, §27.4; ADR-011 C.4, H.1), under both executors. A child inherits its
creator's base priority; the principal changes it within the range the handle records, whether
the child waits, is queued or runs, and the child itself observes the change through Process >>
priority; RuntimeDiagnostics processes shows the band and the pool (§31). A band outside the
range is InvalidPriority and changes nothing; a task whose outcome is observable keeps the
priority it ran with. The order the bands impose is a latency effect (§27.2): the reference
executor shows it deterministically per seed (the Rust tests of mt-interp,
base_priority_orders_the_bands_in_reference_mode), while the parallel executor runs two tasks of
different bands at once on different workers, so no test here asserts an order. Without a
secondary pool, the default configuration, #secondary is refused with InvalidArgument before
anything is created (§27.4); the CLI tests of manytalk run the secondary pool itself (manytalk
--secondary-pool N). Spawned blocks reach no state of the test case: it is process-owned. A task
held at a checkpoint waits at a name fresh per run, an object ID in it: an arrival is kept for the
session (ADR-011 A.1), so the tests run twice in one image (ADR-028 O.4 item 2)."
Class {
	#name : #TaskSchedulingTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #fixture }
TaskSchedulingTest >> rowNamed: aName [
	"The RuntimeDiagnostics processes record { pid. name. band. state. waitKind. steps. pool } of
	the process named aName, or nil."
	^ RuntimeDiagnostics processes detect: [ :each | (each at: 2) = aName ] ifNone: [ nil ]
]

{ #category : #fixture }
TaskSchedulingTest >> waitUntilWaiting: aName [
	"Yields until the process named aName is parked (it may run on another worker meanwhile), and
	answers the record that showed it.
	Each look reads one snapshot: a process another worker runs at the moment of a snapshot is in
	it without its name (§31, RuntimeDiagnostics processes), so a second snapshot could miss the
	process the first one found — the stage-7 gate's flagged soak met it, slice WS-D8.2 — also
	one that parked, when it is woken for nothing (ADR-011 B.2)."
	| var row |
	[ row := self rowNamed: aName.
		row notNil and: [ (row at: 4) == #waiting ] ]
		whileFalse: [ Processor yield ].
	^ row
]

{ #category : #tests }
TaskSchedulingTest >> testChildInheritsTheCreatorsBasePriority [
	| task |
	task := Task execute: [ Processor activeProcess priority ].
	self assert: 1 equals: task priority.
	self assert: 1 equals: task value.
	self assert: 1 equals: Processor activeProcess priority
]

{ #category : #tests }
TaskSchedulingTest >> testAWaitingTaskChangesBand [
	| task go |
	go := ('bandWaiterGo' , (Array new: 1) objectId printString) asSymbol.
	task := Task execute: [
		Processor activeProcess name: 'bandWaiter'.
		Checkpoint await: go.
		Processor activeProcess priority ].
	self assert: 1 equals: ((self waitUntilWaiting: 'bandWaiter') at: 3).
	task priority: 2.
	self assert: 2 equals: task priority.
	self assert: 2 equals: ((self waitUntilWaiting: 'bandWaiter') at: 3).
	task priority: 0.
	self assert: 0 equals: ((self waitUntilWaiting: 'bandWaiter') at: 3).
	Checkpoint reach: go.
	self assert: 0 equals: task value.
	self assert: 0 equals: task priority
]

{ #category : #tests }
TaskSchedulingTest >> testAQueuedOrRunningTaskObservesItsNewBand [
	"Queued (the reference executor has not run it yet) or running (another worker has): either
	way the child sees the change and ends."
	| task |
	task := Task execute: [
		[ Processor activeProcess priority = 0 ] whileFalse: [ Processor yield ].
		#lowered ].
	task priority: 0.
	self assert: #lowered equals: task value.
	self assert: 0 equals: task priority
]

{ #category : #tests }
TaskSchedulingTest >> testAGrandchildInheritsAChangedPriority [
	| task go |
	go := ('inheritingParentGo' , (Array new: 1) objectId printString) asSymbol.
	task := Task execute: [
		Processor activeProcess name: 'inheritingParent'.
		Checkpoint await: go.
		[ Processor activeProcess priority ] future value ].
	self waitUntilWaiting: 'inheritingParent'.
	task priority: 2.
	Checkpoint reach: go.
	self assert: 2 equals: task value
]

{ #category : #tests }
TaskSchedulingTest >> testAPriorityOutsideTheRangeChangesNothing [
	| task go |
	go := ('rangeWaiterGo' , (Array new: 1) objectId printString) asSymbol.
	task := Task execute: [
		Processor activeProcess name: 'rangeWaiter'.
		Checkpoint await: go.
		Processor activeProcess priority ].
	self should: [ task priority: 3 ] raise: InvalidPriority.
	self should: [ task priority: -1 ] raise: InvalidPriority.
	self should: [ task priority: nil ] raise: InvalidPriority.
	self should: [ task priority: #high ] raise: InvalidPriority.
	self assert: 1 equals: task priority.
	self assert: 1 equals: ((self waitUntilWaiting: 'rangeWaiter') at: 3).
	Checkpoint reach: go.
	self assert: 1 equals: task value
]

{ #category : #tests }
TaskSchedulingTest >> testATerminalTaskKeepsThePriorityItRanWith [
	"A cancellation of a terminal target is a no-op for its principal (§8.11.4); so is a
	priority change once the task's outcome is observable."
	| task |
	task := Task execute: [ 7 ].
	self assert: 7 equals: task value.
	self assert: task == (task priority: 2).
	self assert: 1 equals: task priority
]

{ #category : #tests }
TaskSchedulingTest >> testTheDefaultPoolIsNamedAndInherited [
	| named inherited |
	named := Task
		execute: [
			Processor activeProcess name: 'defaultPoolProbe'.
			((RuntimeDiagnostics processes detect: [ :each | (each at: 2) = 'defaultPoolProbe' ]) at: 7) ]
		on: #default.
	self assert: #default equals: named value.
	inherited := Task execute: [
		Processor activeProcess name: 'inheritedPoolProbe'.
		((RuntimeDiagnostics processes detect: [ :each | (each at: 2) = 'inheritedPoolProbe' ]) at: 7) ].
	self assert: #default equals: inherited value
]

{ #category : #tests }
TaskSchedulingTest >> testAnUnknownPoolIsRefused [
	self should: [ Task execute: [ 1 ] on: #nowhere ] raise: InvalidArgument.
	self should: [ Task execute: [ 1 ] on: 3 ] raise: InvalidArgument.
	self should: [ [ 1 ] privateSpawnUnder: #() transferTo: nil on: #elsewhere controlled: false ]
		raise: InvalidArgument
]

{ #category : #tests }
TaskSchedulingTest >> testTheSecondaryPoolRunsItsChildOrIsRefused [
	"Refused with InvalidArgument without a secondary pool (the default configuration, §27.4);
	with manytalk --secondary-pool N the child runs there and its own children inherit it."
	| task |
	task := [
		Task
			execute: [
				Processor activeProcess name: 'secondaryProbe'.
				[ Processor activeProcess name: 'secondaryGrandchild'.
				  ((RuntimeDiagnostics processes detect: [ :each | (each at: 2) = 'secondaryGrandchild' ]) at: 7) ]
					future value ]
			on: #secondary ]
		on: InvalidArgument
		do: [ :e | e return: nil ].
	task isNil ifTrue: [ ^ self ].
	self assert: #secondary equals: task value
]
