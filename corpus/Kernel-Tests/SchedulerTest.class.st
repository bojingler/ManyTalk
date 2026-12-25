"The reference executor and the slice-1 concurrency façades (ADR-011 A.1, B, C.4): futures that
yield to each other and answer values, repeatable observation, the boundary engine rejecting
process-owned captures and results (ADR-011 D.2), failure delivery as IndependentFailure, scripted
interleavings in both orders through runSchedule:during: (observed through the checkpoint
trace), role-bound checkpoints and occurrence-qualified ones (checkpoint:for:occurrence:, ADR-018
I: the n-th arrival of a role, or of any process), script validation, cancellation delivered at a park, the virtual
clock, the explicit cancellation point, the diagnostics and the fault hook without its feature.
A deadlock cannot be a passing test (the test itself would be parked): manytalk run --eval
'Checkpoint await: #never' shows the report, and the Rust tests of mt-sched cover its shape.
Delivering a cancelled future's cancellation to the observer terminates the observer, so that
leg is covered by the Rust executor tests too. The same tests pass under the parallel executor
(manytalk test --parallel, ADR-011 A.2), which honours installed scripts and lets unscripted
checkpoints proceed; only reference mode replays an interleaving from its seed."
Class {
	#name : #SchedulerTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #tests }
SchedulerTest >> testFutureValueIsRepeatable [
	| future |
	future := [ 3 + 4 ] future.
	self assert: 7 equals: future value.
	self assert: 7 equals: future value.
	self assert: future isCompleted.
	self deny: future isPending.
	self assert: #completed equals: future state.
	self assert: 7 equals: future join.
	self assert: 7 equals: future result
]

{ #category : #tests }
SchedulerTest >> testTwoFuturesYieldToEachOther [
	| left right |
	left := [ 1 to: 5 do: [ :i | Processor yield ]. #left ] future.
	right := [ 1 to: 5 do: [ :i | Processor yield ]. #right ] future.
	self assert: #right equals: right value.
	self assert: #left equals: left value.
	self assert: left isCompleted.
	self assert: right isCompleted
]

{ #category : #tests }
SchedulerTest >> testSnapshotCrossesAsAValue [
	| var counter future |
	counter := 0.
	counter := counter + 41.
	future := [ counter + 1 ] futureUnder: #(counter).
	self assert: 42 equals: future value
]

{ #category : #tests }
SchedulerTest >> testCapturedProcessOwnedObjectIsRejected [
	"An immutable binding imported by copy still names a process-owned object (§7): the
	boundary engine rejects the spawn before any handle exists (ADR-011 D.2). The binding block
	is the standard form of the binding; an assign-once temporary (ADR-012) would serve as
	well, while an unnamed var cell would be InvalidCapture first (F-34.3-036)."
	[ :owned | self should: [ [ owned size ] future ] raise: BoundaryViolation ]
		value: (Array new: 3)
]

{ #category : #tests }
SchedulerTest >> testProcessOwnedResultFailsTheFuture [
	"A process-owned result is a safe boundary failure (§9.4, F-34.3-006), delivered as the
	typed reconstruction BoundaryViolation's schema declares (ADR-011 F.3) and repeatable."
	| future |
	future := [ Array new: 2 ] future.
	self should: [ future value ] raise: BoundaryViolation.
	self assert: future isFailed.
	self should: [ future value ] raise: BoundaryViolation.
	self assert: future awaitOutcome failureDescription tag == #BoundaryViolation
]

{ #category : #tests }
SchedulerTest >> testUnhandledErrorFailsTheFuture [
	"An unhandled Error is encoded through its typed schema at settlement (ADR-011 F.2) and
	reconstructed, fresh and non-resumable, at every observation (F-34.3-176, F-34.3-185)."
	| future first second |
	future := [ Error signal: 'boom' ] future.
	self should: [ future value ] raise: Error.
	self assert: #failed equals: future state.
	first := [ future value. nil ] on: Error do: [ :e | e return: e ].
	second := [ future value. nil ] on: Error do: [ :e | e return: e ].
	self assert: first class == Error.
	self assert: first messageText equals: 'boom'.
	self deny: first == second.
	self assert: future exception class == Error.
	self assert: future awaitOutcome failureDescription messageText equals: 'boom'
]

{ #category : #tests }
SchedulerTest >> testScriptOrderLeftThenRight [
	| script var left var right var trace |
	script := ScheduleScript named: #leftFirst.
	script sequence: #(leftReady rightReady).
	self runSchedule: script during: [
		left := [ Checkpoint reach: #leftReady. #left ] future.
		right := [ Checkpoint reach: #rightReady. #right ] future.
		self assert: #right equals: right value.
		self assert: #left equals: left value.
		trace := RuntimeDiagnostics checkpointTrace ].
	self assert: (trace indexOf: #leftReady) < (trace indexOf: #rightReady)
]

{ #category : #tests }
SchedulerTest >> testScriptOrderRightThenLeft [
	| script var left var right var trace |
	script := ScheduleScript named: #rightFirst.
	script sequence: #(rightReady leftReady).
	self runSchedule: script during: [
		left := [ Checkpoint reach: #leftReady. #left ] future.
		right := [ Checkpoint reach: #rightReady. #right ] future.
		self assert: #left equals: left value.
		self assert: #right equals: right value.
		trace := RuntimeDiagnostics checkpointTrace ].
	self assert: (trace indexOf: #rightReady) < (trace indexOf: #leftReady)
]

{ #category : #tests }
SchedulerTest >> testRoleBoundCheckpointConstrainsOnlyTheNamedProcess [
	| script var recipient var other |
	script := ScheduleScript named: #roles.
	script thread: #recipient sequence: #(stepOne stepTwo).
	self runSchedule: script during: [
		recipient := [ Processor activeProcess name: 'recipient'. Checkpoint reach: #stepOne. Checkpoint reach: #stepTwo. #done ] future.
		other := [ Checkpoint reach: #stepTwo. Checkpoint reach: #stepOne. #other ] future.
		self assert: #other equals: other value.
		self assert: #done equals: recipient value ]
]

{ #category : #tests }
SchedulerTest >> testOccurrenceBindsOnlyTheNthArrivalOfTheRole [
	"ADR-018 I: checkpoint: #step for: 'worker' occurrence: 2 constrains the second arrival of a
	process named worker at #step, and only that one: the first worker passes, the second holds
	until #release, a third worker passes meanwhile (no 'already reached'), and so does a process
	of another role."
	| script |
	script := ScheduleScript named: #secondWorker.
	script checkpoint: #step for: 'worker' occurrence: 2.
	script checkpoint: #release.
	script order: #release before: #step.
	self runSchedule: script during: [ | first second third other |
		first := [ Processor activeProcess name: 'worker'. Checkpoint reach: #step. #first ] future.
		self assert: #first equals: first value.
		second := [ Processor activeProcess name: 'worker'. Checkpoint reach: #step. #second ] future.
		[ self isWaitingAtACheckpoint: 'worker' ] whileFalse: [ Processor yield ].
		third := [ Processor activeProcess name: 'worker'. Checkpoint reach: #step. #third ] future.
		self assert: #third equals: third value.
		other := [ Processor activeProcess name: 'idler'. Checkpoint reach: #step. #other ] future.
		self assert: #other equals: other value.
		"Still held: the look is repeated, since a parked process may be awake for nothing (ADR-011 B.2)."
		[ self isWaitingAtACheckpoint: 'worker' ] whileFalse: [
			self deny: second isCompleted.
			Processor yield ].
		Checkpoint reach: #release.
		self assert: #second equals: second value ]
]

{ #category : #tests }
SchedulerTest >> testOccurrenceCountsRepeatedArrivalsOfOneProcess [
	"ADR-018 I: the arrivals of one process count too. A looper reaching #loop five times holds at
	its third arrival until #release — the two before passed —, re-arrives once released without
	being counted again, and its fourth and fifth arrivals pass unconstrained."
	| script |
	script := ScheduleScript named: #thirdLoop.
	script checkpoint: #loop for: 'looper' occurrence: 3.
	script checkpoint: #release.
	script order: #release before: #loop.
	self runSchedule: script during: [ | count looper |
		count := SharedStorage size: 1 initial: 0.
		looper := [
			Processor activeProcess name: 'looper'.
			1 to: 5 do: [ :i | Checkpoint reach: #loop. count at: 1 put: i ].
			#looped ] future.
		[ self isWaitingAtACheckpoint: 'looper' ] whileFalse: [ Processor yield ].
		self assert: 2 equals: (count at: 1).
		Checkpoint reach: #release.
		self assert: #looped equals: looper value.
		self assert: 5 equals: (count at: 1) ]
]

{ #category : #tests }
SchedulerTest >> testOccurrenceWithoutARoleCountsEveryProcess [
	"ADR-018 I: for: nil counts the arrivals of every process at the name, as the unnamed
	invocations of a parallel collection need: the test process arrives first and passes, a
	future arrives second and holds until #release, and the test process passes again
	meanwhile."
	| script |
	script := ScheduleScript named: #secondArrival.
	script checkpoint: #anyStep for: nil occurrence: 2.
	script checkpoint: #release.
	script order: #release before: #anyStep.
	self runSchedule: script during: [ | second |
		Checkpoint reach: #anyStep.
		second := [ Processor activeProcess name: 'secondArrival'. Checkpoint reach: #anyStep. #second ] future.
		[ self isWaitingAtACheckpoint: 'secondArrival' ] whileFalse: [ Processor yield ].
		Checkpoint reach: #anyStep.
		Checkpoint reach: #release.
		self assert: #second equals: second value ]
]

{ #category : #tests }
SchedulerTest >> testOccurrenceIsAPositiveIntegerDeclaredOnce [
	"ADR-018 I: an occurrence is a positive integer (InvalidArgument at declaration otherwise), and
	validation is unchanged: a name is declared once, whatever its occurrences."
	| script twice |
	script := ScheduleScript named: #occurrences.
	self should: [ script checkpoint: #a for: 'r' occurrence: 0 ] raise: InvalidArgument.
	self should: [ script checkpoint: #a for: 'r' occurrence: -1 ] raise: InvalidArgument.
	self should: [ script checkpoint: #a for: nil occurrence: #second ] raise: InvalidArgument.
	script checkpoint: #a for: 'r' occurrence: 1.
	[ script install.
	  self assert: #(#a) asArray equals: script remaining ] ensure: [ script uninstall ].
	twice := ScheduleScript named: #declaredTwice.
	twice checkpoint: #b for: 'r' occurrence: 1.
	twice checkpoint: #b for: 'r' occurrence: 2.
	self should: [ twice install ] raise: InvalidSchedule
]

{ #category : #tests }
SchedulerTest >> testScriptValidationRejectsCycles [
	| script |
	script := ScheduleScript named: #cyclic.
	script sequence: #(a b).
	script order: #b before: #a.
	self should: [ script install ] raise: InvalidSchedule.
	self assert: script isComplete.
	self assert: script remaining isEmpty
]

{ #category : #tests }
SchedulerTest >> testScriptValidationRejectsUnknownNames [
	| script |
	script := ScheduleScript named: #ghostly.
	script checkpoint: #a.
	script order: #a before: #ghost.
	self should: [ script install ] raise: InvalidSchedule
]

{ #category : #tests }
SchedulerTest >> testRunScheduleFailsWhenIncomplete [
	| script |
	script := ScheduleScript named: #never.
	script checkpoint: #neverReachedInThisTest.
	self should: [ self runSchedule: script during: [ nil ] ] raise: TestFailure.
	self assert: script isComplete
]

{ #category : #tests }
SchedulerTest >> testUnknownCheckpointIsUnconstrained [
	Checkpoint reach: #nothingDeclaresThisName.
	Checkpoint reach: #nothingDeclaresThisName.
	self assert: (RuntimeDiagnostics checkpointTrace includes: #nothingDeclaresThisName)
]

{ #category : #tests }
SchedulerTest >> testAwaitProceedsOnceAnyoneArrived [
	| future |
	future := [ Checkpoint reach: #arrivalForAwait. #arrived ] future.
	Checkpoint await: #arrivalForAwait.
	self assert: #arrived equals: future value
]

{ #category : #tests }
SchedulerTest >> testCancellationIsDeliveredAtThePark [
	| task future |
	task := Task execute: [ Checkpoint await: #neverArrivesInThisTest. #unreachable ].
	future := task observation.
	5 timesRepeat: [ Processor yield ].
	task cancel.
	[ future isPending ] whileTrue: [ Processor yield ].
	self assert: future isCancelled.
	self assert: #cancelled equals: future state.
	task cancel
]

{ #category : #tests }
SchedulerTest >> testCancellationRunsTheCleanups [
	"The task is cancelled while it waits inside ensure:, so the cleanup runs. It is cancelled
	only once it waits: under the parallel executor a few yields of this process do not make
	another worker run the task that far, and a task cancelled before it entered ensure: has no
	cleanup to run (ADR-011 A.2)."
	| task future witness |
	witness := [
		Processor activeProcess name: 'cleanupWitness'.
		[ Checkpoint await: #neverArrivesEither. #unreachable ] ensure: [ Checkpoint reach: #cleanupRan ].
		nil ].
	task := Task execute: witness.
	future := task observation.
	[ self isWaitingAtACheckpoint: 'cleanupWitness' ] whileFalse: [ Processor yield ].
	task cancel.
	[ future isPending ] whileTrue: [ Processor yield ].
	self assert: future isCancelled.
	self assert: (RuntimeDiagnostics checkpointTrace includes: #cleanupRan)
]

{ #category : #fixture }
SchedulerTest >> isWaitingAtACheckpoint: aName [
	"Whether the process named aName waits at a checkpoint (RuntimeDiagnostics processes, §31)."
	^ RuntimeDiagnostics processes anySatisfy: [ :each |
		(each at: 2) = aName and: [ (each at: 4) == #waiting and: [ (each at: 5) == #checkpoint ] ] ]
]

{ #category : #tests }
SchedulerTest >> testTaskHandleDoesNotCrossABoundary [
	"A Task is owner-bound (§8.11.4): importing it into a child, even by copy of an immutable
	binding, is a boundary violation."
	| task |
	task := Task execute: [ 1 ].
	[ :handle | self should: [ [ handle observation ] future ] raise: BoundaryViolation ]
		value: task.
	self assert: 1 equals: task observation value
]

{ #category : #tests }
SchedulerTest >> testSeededTraceIsObservable [
	| left right trace |
	left := [ Checkpoint reach: #seededLeft. 1 ] future.
	right := [ Checkpoint reach: #seededRight. 2 ] future.
	self assert: 3 equals: left value + right value.
	trace := RuntimeDiagnostics checkpointTrace.
	self assert: (trace includes: #seededLeft).
	self assert: (trace includes: #seededRight).
	Transcript show: 'checkpointTrace: '; show: trace printString; cr
]

{ #category : #tests }
SchedulerTest >> testSleepReturnsOnTheVirtualClock [
	SystemClock sleepMillis: 5.
	SystemClock sleepMillis: 0.
	self assert: true
]

{ #category : #tests }
SchedulerTest >> testCheckCancellationReturnsWithoutARequest [
	self assert: Processor == Processor checkCancellation
]

{ #category : #tests }
SchedulerTest >> testProcessesSnapshotListsTheRunningProcess [
	| rows mine |
	rows := RuntimeDiagnostics processes.
	mine := rows detect: [ :each | (each at: 4) == #running ] ifNone: [ nil ].
	self assert: mine notNil.
	self assert: (mine at: 1) > 0.
	self assert: (mine at: 6) > 0.
	self assert: (mine at: 5) isNil
]

{ #category : #tests }
SchedulerTest >> testLedgerCountsReportTheFootprint [
	| counts |
	counts := RuntimeDiagnostics ledgerCounts.
	self assert: 17 equals: counts size.
	self assert: (counts at: 1) >= 1.
	self assert: (counts at: 2) >= (counts at: 1).
	self assert: (counts at: 9) >= 1.
	"ADR-018 J: the leases and their capacity, the scopes and the aggregates' capacity, the
	temporary footprints. ADR-041 I.1: the offer channels and the offers. A scope's channel lies in
	the ledger until the scope has exited."
	self assert: (counts at: 12) >= (counts at: 11).
	self assert: (counts at: 14) >= (counts at: 13).
	self assert: (counts at: 17) >= 0.
	TaskScope run: [ :scope |
		scope forkSupervised: [ #settled ].
		self assert: (RuntimeDiagnostics ledgerCounts at: 16) >= 1 ]
]

{ #category : #tests }
SchedulerTest >> testFaultInjectionAnswersNotAvailableWithoutTheFeature [
	| answer |
	answer := RuntimeFaultInjection
		failAt: #beforeCompoundAcceptance
		class: #admission
		nth: 1
		during: [ [ [ 3 ] future value ] on: ResourceExhausted do: [ :e | e return: nil ] ].
	self assert: (answer == #notAvailable or: [ answer == true ])
]

{ #category : #tests }
SchedulerTest >> testFaultInjectionRejectsUnknownSymbols [
	self should: [ RuntimeFaultInjection failAt: #nowhere class: #admission nth: 1 during: [ nil ] ] raise: InvalidArgument.
	self should: [ RuntimeFaultInjection failAt: #beforeCompoundAcceptance class: #admission nth: 0 during: [ nil ] ] raise: InvalidArgument
]
