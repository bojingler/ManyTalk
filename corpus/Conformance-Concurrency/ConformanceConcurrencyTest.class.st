"Conformance tests for futures, tasks, outcome observation, the §8.11 handles and process
lifecycle (spec §8.8, §8.11, §9, §9.8; Companion §1; ADR-011 A.1, C.4, C.5): an owned mutable
result fails the future safely (F-34.3-006), region creation cancelled before and after its
acceptance (F-34.3-013), awaitOutcome answering a producer's cancellation and failure as data
without touching the observer (F-34.3-106, F-34.3-107), observer cancellation interrupting an
outcome wait without reaching the producer (F-34.3-108, F-34.3-109), repeated observations
preserving result identity (F-34.3-110), a cancelled producer observed through value, join
and claim signalling ProducerCancelled, which fails the observer instead of cancelling it, while
the observer's own cancellation still arrives as cancellation (F-34.3-213, F-34.3-214, the
Foundation revision of 2026-10-19), observation handles, copied control handles and Process
references granting no authority (F-34.3-131 to F-34.3-133), and what a terminated process
leaves behind and what survives it (C-6-001, C-6-002). Every method cites the §34.3 or Companion
§6 bullet it covers.

Processes report to the test through SharedStorage cells (the observation channel of the
harness: values, Symbols and protocol objects only); scripted interleavings use
runSchedule:during: with one method per order and bind checkpoint names to process roles with
checkpoint:for:, the role being the process name a body sets with Processor activeProcess name:
(ADR-011 A.1). Spawned blocks import their temporaries as assign-once bindings, by copy and
without a plan (ADR-012), or through binding blocks — a `var` cell is snapshotted by name in the
plan of the operation (execute:under:, futureUnder:, ADR-013) where a test needs one — and never
mention self, whose storage is process-owned (F-34.3-034). A child's failure reaches an observer
typed when its class has a typed escape schema (ADR-011 F.3, §19.11.8): the safe boundary failure
of an inadmissible result arrives as BoundaryViolation, not as IndependentFailure. Every test
passes since WS-F2 and WS-C landed (M2 round 2)."
Class {
	#name : #ConformanceConcurrencyTest,
	#superclass : #TestCase,
	#category : 'Conformance-Concurrency'
}

{ #category : #fixture }
ConformanceConcurrencyTest >> settle: aFuture [
	"Yield until aFuture is terminal; answer it. A polling wait that delivers nothing: the
	outcome is read through the state protocol afterwards."
	[ aFuture isPending ] whileTrue: [ Processor yield ].
	^ aFuture
]

{ #category : #tests }
ConformanceConcurrencyTest >> testOwnedMutableResultFailsTheFuture [
	<conforms: 'F-34.3-006'>
	| future shared |
	"§34.3 'owned mutable future results': a newly allocated exclusively owned mutable object is
	not silently converted into a shared result; the future fails with a safe boundary failure
	(§9.4, §9.7) at every observation and the object is never exposed, while values and shared
	references are answered. The failure is published like an unhandled exception (ADR-011 C.3,
	F.3): BoundaryViolation has a typed escape schema, so value delivers a fresh BoundaryViolation
	(§19.11.8), never IndependentFailure."
	future := [ OrderedCollection new ] future.
	self should: [ future value ] raise: BoundaryViolation.
	self assert: future isFailed.
	self assert: #failed equals: future state.
	self should: [ future value ] raise: BoundaryViolation.
	self should: [ future join ] raise: BoundaryViolation.
	self assert: 'abc' equals: [ 'abc' ] future value.
	self assert: 7 equals: [ 3 + 4 ] future value.
	shared := SharedStorage size: 1 initial: 3.
	self assert: ([ shared ] future) value == shared.
	self assert: ([ shared readOnly ] future) value isReadOnly
]

{ #category : #tests }
ConformanceConcurrencyTest >> testOwnedMutableResultOutcomeIsASafeFailure [
	<conforms: 'F-34.3-006'>
	| outcome |
	"§34.3 'owned mutable future results', the outcome-as-data leg (§9.8.2): awaitOutcome answers
	a failed outcome whose description carries the BoundaryViolation tag, runs no handler of the
	observer and exposes no exception."
	outcome := [ [ OrderedCollection new ] future awaitOutcome ] on: Error do: [ :e | e return: #handlerRan ].
	self deny: outcome == #handlerRan.
	self assert: outcome isFailed.
	self deny: outcome isSucceeded.
	self assert: outcome failureDescription tag == #BoundaryViolation.
	self deny: (outcome failureDescription isKindOf: Exception)
]

{ #category : #tests }
ConformanceConcurrencyTest >> testRegionCreationCancelledBeforeAcceptance [
	<conforms: 'F-34.3-013'>
	| script log var task |
	"§34.3 'region creation cancelled before and after acceptance', order 1: the task's
	cancellation is delivered at the runtime-internal checkpoint #regionCreateBeforeAcceptance,
	regionCreate's suspension point before acceptance (ADR-011 A.1; §4.12.1 'cancellation before
	acceptance'): no region is established, the ensure: block logs nil and the outcome is
	Cancelled."
	script := ScheduleScript named: #cancelBeforeRegionAcceptance.
	script checkpoint: #regionCreateBeforeAcceptance for: #worker.
	script checkpoint: #cancelRequested.
	script order: #cancelRequested before: #regionCreateBeforeAcceptance.
	log := SharedStorage size: 1 initial: #untouched.
	self runSchedule: script during: [
		task := Task
			execute: [
				| var region |
				Processor activeProcess name: 'worker'.
				[ region := OwnedRegion create.
				  Checkpoint reach: #afterCreate ]
					ensure: [ log at: 1 put: (region ifNil: [ nil ] ifNotNil: [ :r | r descriptor ]) ] ].
		Checkpoint await: #regionCreateBeforeAcceptance.
		task cancel.
		Checkpoint reach: #cancelRequested.
		self settle: task observation ].
	self assert: task observation isCancelled.
	self assert: (log at: 1) isNil
]

{ #category : #tests }
ConformanceConcurrencyTest >> testRegionCreationCancelledAfterAcceptance [
	<conforms: 'F-34.3-013'>
	| script log var task descriptor |
	"§34.3 'region creation cancelled before and after acceptance', order 2: the cancellation is
	delivered at #afterCreate, after the acceptance: the outcome is Cancelled, the descriptor is
	published and identifies a region nobody may use — the OwnedRegion itself cannot cross
	(BoundaryViolation), the descriptor names but grants nothing (§4.11.2) and the terminated
	owner's storage is inaccessible (Companion §1.2)."
	script := ScheduleScript named: #cancelAfterRegionAcceptance.
	script checkpoint: #afterCreate for: #worker.
	script checkpoint: #cancelRequested.
	script order: #cancelRequested before: #afterCreate.
	log := SharedStorage size: 2 initial: #untouched.
	self runSchedule: script during: [
		task := Task
			execute: [
				| var region |
				Processor activeProcess name: 'worker'.
				[ region := OwnedRegion create.
				  [ log at: 2 put: region ] on: BoundaryViolation do: [ :e | e return: (log at: 2 put: #rejected) ].
				  Checkpoint reach: #afterCreate ]
					ensure: [ log at: 1 put: (region ifNil: [ nil ] ifNotNil: [ :r | r descriptor ]) ] ].
		Checkpoint await: #afterCreate.
		task cancel.
		Checkpoint reach: #cancelRequested.
		self settle: task observation ].
	self assert: task observation isCancelled.
	descriptor := log at: 1.
	self assert: descriptor class == RegionDescriptor.
	self assert: descriptor regionId isInteger.
	self deny: descriptor isSealed.
	self assert: (log at: 2) == #rejected
]

{ #category : #tests }
ConformanceConcurrencyTest >> testAwaitOutcomeAnswersCancellationOfAParkedProducerAsData [
	<conforms: 'F-34.3-106'>
	| script var task var outcome log var cleanupRan |
	"§34.3 'awaitOutcome returning cancellation data without cancelling the observer' (§9.8.3,
	§8.8), order 1: the producer parks at a checkpoint after some work and is cancelled there;
	the observer's awaitOutcome answers an Outcome that isCancelled, the observer continues, its
	own cancellation state is untouched (checkCancellation returns) and its ensure: block ran
	only on the way out."
	script := ScheduleScript named: #cancelWhileProducerParked.
	script checkpoint: #producerParked for: #producer.
	script checkpoint: #cancelRequested.
	script order: #cancelRequested before: #producerParked.
	log := SharedStorage size: 1 initial: nil.
	cleanupRan := false.
	self runSchedule: script during: [
		task := Task
			execute: [
				Processor activeProcess name: 'producer'.
				log at: 1 put: #working.
				Checkpoint reach: #producerParked.
				#unreachable ].
		Checkpoint await: #producerParked.
		task cancel.
		Checkpoint reach: #cancelRequested.
		outcome := [ task observation awaitOutcome ] ensure: [ cleanupRan := true ] ].
	self assert: (log at: 1) == #working.
	self assert: outcome isCancelled.
	self deny: outcome isSucceeded.
	self deny: outcome isFailed.
	self assert: outcome cancellationDescription notNil.
	self assert: task observation isCancelled.
	self assert: cleanupRan.
	self assert: Processor checkCancellation == Processor
]

{ #category : #tests }
ConformanceConcurrencyTest >> testAwaitOutcomeAnswersCancellationOfAnUnstartedProducerAsData [
	<conforms: 'F-34.3-106'>
	| script var task var outcome log |
	"§34.3 'awaitOutcome returning cancellation data without cancelling the observer', order 2:
	the producer holds at its first checkpoint, before any work, until the request is recorded,
	and is cancelled there: its body never ran (the log stays empty), the outcome isCancelled and
	the observer is unaffected."
	script := ScheduleScript named: #cancelBeforeProducerStarts.
	script checkpoint: #producerStarts for: #producer.
	script checkpoint: #cancelRequested.
	script order: #cancelRequested before: #producerStarts.
	log := SharedStorage size: 1 initial: nil.
	self runSchedule: script during: [
		task := Task
			execute: [
				Processor activeProcess name: 'producer'.
				Checkpoint reach: #producerStarts.
				log at: 1 put: #ran.
				#done ].
		Checkpoint await: #producerStarts.
		task cancel.
		Checkpoint reach: #cancelRequested.
		outcome := task observation awaitOutcome ].
	self assert: outcome isCancelled.
	self assert: (log at: 1) isNil.
	self assert: task observation isCancelled.
	self assert: Processor checkCancellation == Processor
]

{ #category : #tests }
ConformanceConcurrencyTest >> testProducerFailureIsAnsweredAsDataWithoutObserverHandlers [
	<conforms: 'F-34.3-107'>
	| var handlerRan outcome |
	"§34.3 'producer failure returning a safe description without invoking observer failure
	handlers' (§9.8.1–9.8.2): awaitOutcome under on: Error do: answers an Outcome that isFailed
	whose description carries the tag #Error and the message text; the observer's handler never
	runs and the description is a read-only record, not an Exception."
	handlerRan := false.
	outcome := [ [ Error signal: 'boom' ] future awaitOutcome ]
		on: Error
		do: [ :e | handlerRan := true. e return: nil ].
	self deny: handlerRan.
	self assert: outcome isFailed.
	self assert: outcome failureDescription tag == #Error.
	self assert: 'boom' equals: outcome failureDescription messageText.
	self deny: (outcome failureDescription isKindOf: Exception).
	self assert: outcome failureDescription isReadOnly
]

{ #category : #tests }
ConformanceConcurrencyTest >> testObserverCancelledWhileParkedInAwaitOutcome [
	<conforms: 'F-34.3-108'>
	<conforms: 'F-34.3-109'>
	| script log var producer var observer |
	"§34.3 'observer cancellation interrupting a pending outcome wait' and 'cancelling an outcome
	wait not cancelling the producer' (§9.8.3), order 1: observer O awaits a pending producer P
	and is cancelled at the runtime-internal checkpoint #awaitOutcomeParked (ADR-011 A.1, reached
	right before the park): O's ensure: runs, O's outcome is Cancelled and P is still pending.
	The test then releases P, which completes, and the test's own awaitOutcome isSucceeded with
	the result: the observer's cancellation never reached the producer."
	script := ScheduleScript named: #cancelObserverWhileParkedInAwaitOutcome.
	script checkpoint: #producerHold for: #producer.
	script checkpoint: #awaitOutcomeParked for: #observer.
	script checkpoint: #cancelObserver.
	script checkpoint: #releaseProducer.
	script order: #cancelObserver before: #awaitOutcomeParked.
	script order: #awaitOutcomeParked before: #releaseProducer.
	script order: #releaseProducer before: #producerHold.
	log := SharedStorage size: 1 initial: nil.
	self runSchedule: script during: [
		producer := [ Processor activeProcess name: 'producer'. Checkpoint reach: #producerHold. 42 ] future.
		observer := Task
			execute: [
				Processor activeProcess name: 'observer'.
				[ producer awaitOutcome ] ensure: [ log at: 1 put: #observerCleanup ] ]
			under: #(producer).
		Checkpoint await: #awaitOutcomeParked.
		observer cancel.
		Checkpoint reach: #cancelObserver.
		self settle: observer observation.
		self assert: observer observation isCancelled.
		self assert: (log at: 1) == #observerCleanup.
		self assert: producer isPending.
		Checkpoint reach: #releaseProducer.
		self assert: producer awaitOutcome isSucceeded.
		self assert: 42 equals: producer awaitOutcome result ].
	self assert: 42 equals: producer value.
	self assert: producer isCompleted
]

{ #category : #tests }
ConformanceConcurrencyTest >> testObserverCancelledBeforeTheWait [
	<conforms: 'F-34.3-108'>
	<conforms: 'F-34.3-109'>
	| script log var producer var observer |
	"§34.3 'observer cancellation interrupting a pending outcome wait' and 'cancelling an outcome
	wait not cancelling the producer', order 2: the observer is cancelled at its first checkpoint,
	before it reaches the wait: its ensure: runs, its outcome is Cancelled, the producer is still
	pending and completes normally once released; the test observes the result through
	awaitOutcome and value."
	script := ScheduleScript named: #cancelObserverBeforeWait.
	script checkpoint: #producerHold for: #producer.
	script checkpoint: #observerStarts for: #observer.
	script checkpoint: #cancelObserver.
	script checkpoint: #releaseProducer.
	script order: #cancelObserver before: #observerStarts.
	script order: #observerStarts before: #releaseProducer.
	script order: #releaseProducer before: #producerHold.
	log := SharedStorage size: 2 initial: nil.
	self runSchedule: script during: [
		producer := [ Processor activeProcess name: 'producer'. Checkpoint reach: #producerHold. 42 ] future.
		observer := Task
			execute: [
				Processor activeProcess name: 'observer'.
				[ Checkpoint reach: #observerStarts.
				  log at: 2 put: producer awaitOutcome isSucceeded ]
					ensure: [ log at: 1 put: #observerCleanup ] ]
			under: #(producer).
		Checkpoint await: #observerStarts.
		observer cancel.
		Checkpoint reach: #cancelObserver.
		self settle: observer observation.
		self assert: observer observation isCancelled.
		self assert: (log at: 1) == #observerCleanup.
		self assert: (log at: 2) isNil.
		self assert: producer isPending.
		Checkpoint reach: #releaseProducer.
		self assert: producer awaitOutcome isSucceeded ].
	self assert: 42 equals: producer value.
	self assert: producer isCompleted
]

{ #category : #tests }
ConformanceConcurrencyTest >> testRepeatedObservationsPreserveResultIdentity [
	<conforms: 'F-34.3-110'>
	| counter future first |
	"§34.3 'repeated observations preserving result identity relationships' (§9.3, §9.8.4): a
	future answering a shared reference answers the same object to every observation — value and
	join repeatedly, awaitOutcome result repeatedly, and across the two protocols — the body ran
	once (the shared counter the body incremented is 1 after every observation) and two
	observations of a value are equal."
	counter := SharedStorage size: 1 initial: 0.
	future := [ counter at: 1 put: (counter at: 1) + 1. counter ] future.
	first := future value.
	self assert: first == counter.
	self assert: future value == first.
	self assert: future join == first.
	self assert: future result == first.
	self assert: 1 equals: (counter at: 1).
	self assert: 'text' equals: [ 'text' ] future value.
	self assert: future awaitOutcome result == first.
	self assert: future awaitOutcome result == future awaitOutcome result.
	self assert: future awaitOutcome isSucceeded.
	self assert: 1 equals: (counter at: 1)
]

{ #category : #tests }
ConformanceConcurrencyTest >> testObservationHandleCannotCancelOrReschedule [
	<conforms: 'F-34.3-131'>
	| task observation |
	"§34.3 'observation handles unable to cancel or change scheduling' (§8.11.2–8.11.5): the
	Future a Task attenuates to grants no cancellation and no scheduling authority — cancel and
	cancellation fail with OwnershipError before inspecting anything (§8.11.8; ADR-011 round 2:
	the selectors exist so that the refusal is a defined failure, not MessageNotUnderstood), there
	is no priority protocol at all and no primitive from a Future to a Task or a
	CancellationCapability (ADR-011 C.5) —, reflection recovers nothing stronger
	(runtime-protected slots, no instance variables), the attempts leave the task's state
	unchanged and the task runs to completion."
	task := Task execute: [ Checkpoint reach: #observed. 7 ].
	observation := task observation.
	self assert: observation class == Future.
	self should: [ observation cancel ] raise: OwnershipError.
	self should: [ observation cancellation ] raise: OwnershipError.
	self should: [ observation priority: 2 ] raise: MessageNotUnderstood.
	self deny: observation isCancelled.
	self deny: (observation respondsTo: #priority:).
	self assert: observation class instanceVariableNames isEmpty.
	self should: [ observation instVarAt: 1 ] raise: Error.
	self should: [ observation instVarAt: 1 put: nil ] raise: Error.
	self assert: 7 equals: observation value.
	self assert: observation isCompleted
]

{ #category : #tests }
ConformanceConcurrencyTest >> testCopiedControlHandleIsUnusableByOtherExecutions [
	<conforms: 'F-34.3-132'>
	| var task log leaked |
	"§34.3 'copied owner-bound control handles remaining unusable by unauthorized executions'
	(§8.11.2 owner-bound, §8.11.5 'independent passage of owner-bound task control handles is
	rejected', §8.11.8): a Task cannot cross as a snapshot, through a binding block, into shared
	storage, into a global binding (ADR-011 E.3) or as a future's result, so no other execution
	ever holds a usable copy; every passage is rejected before any effect and the task completes
	normally under its principal. A Task answered as a future's result fails the future with the
	safe boundary failure, delivered typed (BoundaryViolation, ADR-011 F.3)."
	task := Task execute: [ 1 ].
	log := SharedStorage size: 1 initial: nil.
	self should: [ [ task observation ] futureUnder: #(task) ] raise: BoundaryViolation.
	self should: [ [ :handle | [ handle cancel ] future ] value: task ] raise: BoundaryViolation.
	self should: [ log at: 1 put: task ] raise: BoundaryViolation.
	self assert: (log at: 1) isNil.
	self should: [ Smalltalk at: #ConformanceLeakedTask put: task ] raise: BoundaryViolation.
	self deny: (Smalltalk includesKey: #ConformanceLeakedTask).
	self assert: (task boundaryAssessmentFor: #shared mode: #repeatedSharing) == #inadmissible.
	self assert: (task boundaryAssessmentFor: #child mode: #repeatedSharing) == #inadmissible.
	leaked := [ Task execute: [ 2 ] ] future.
	self should: [ leaked value ] raise: BoundaryViolation.
	self assert: leaked isFailed.
	self assert: 1 equals: task observation value.
	task cancel.
	self assert: task observation isCompleted
]

{ #category : #tests }
ConformanceConcurrencyTest >> testProcessReferenceGrantsNoLifecycleOrContextAuthority [
	<conforms: 'F-34.3-133'>
	| other mine |
	"§34.3 'process identity references granting no lifecycle or context authority' (§8.11.7,
	§8.11.8): another process's Process reference crosses as a non-authorizing reference —
	identity, name, hash and printing work — while priority, isTerminated and renaming fail with
	OwnershipError before any state is read; the active process keeps its intrinsic authority
	over itself."
	other := [ Processor activeProcess name: 'other'. Processor activeProcess ] future value.
	mine := Processor activeProcess.
	self assert: other class == Process.
	self deny: other == mine.
	self assert: other == other.
	self assert: 'other' equals: other name.
	self assert: other identityHash = other identityHash.
	self assert: (other printString beginsWith: 'a Process(').
	self should: [ other priority ] raise: OwnershipError.
	self should: [ other isTerminated ] raise: OwnershipError.
	self should: [ other name: 'renamed' ] raise: OwnershipError.
	self assert: 'other' equals: other name.
	self deny: other isActiveProcess.
	self assert: mine isActiveProcess.
	self deny: mine isTerminated.
	self assert: mine priority isInteger
]

{ #category : #tests }
ConformanceConcurrencyTest >> testTerminatedProcessLeavesOnlyIdentityBehind [
	<conforms: 'C-6-001'>
	| log task process descriptor |
	"Companion §6 'retained aliases and control capabilities after process termination'
	(Companion §1.2, §1.6; §8.11.4, §8.11.8): after task T terminates, T's Process reference is
	identity-only (lifecycle inspection is still OwnershipError), the region descriptor T
	published identifies its region but grants nothing, the principal's cancel is a no-op on the
	terminal target and the observation is unchanged. A global binding may not hold a
	process-owned reference (ADR-011 E.3), so no alias to T's storage outlives T: T's attempt to
	publish its region through a global is rejected. The alias leg proper waits for borrows (M4)."
	log := SharedStorage size: 3 initial: nil.
	task := Task
		execute: [
			| region |
			Processor activeProcess name: 'terminated'.
			region := OwnedRegion create.
			log at: 1 put: Processor activeProcess.
			log at: 2 put: region descriptor.
			[ Smalltalk at: #ConformanceTerminatedStorage put: region ]
				on: BoundaryViolation
				do: [ :e | e return: (log at: 3 put: #rejected) ].
			#done ].
	self assert: task observation value == #done.
	process := log at: 1.
	descriptor := log at: 2.
	self assert: process class == Process.
	self assert: 'terminated' equals: process name.
	self should: [ process isTerminated ] raise: OwnershipError.
	self should: [ process priority ] raise: OwnershipError.
	self assert: descriptor class == RegionDescriptor.
	self assert: descriptor regionId isInteger.
	self deny: descriptor isSealed.
	self assert: (log at: 3) == #rejected.
	self deny: (Smalltalk includesKey: #ConformanceTerminatedStorage).
	task cancel.
	self assert: task observation isCompleted.
	self assert: task observation value == #done
]

{ #category : #tests }
ConformanceConcurrencyTest >> testChildSurvivesCreatorTerminatingWhileItIsPending [
	<conforms: 'C-6-002'>
	| script var creator var child |
	"Companion §6 'independent children surviving creator termination' (Companion §1.1 'An
	independent child is not a structured descendant merely because the terminating process
	created it'; §6.1), order 1: task A creates future B, which holds at a checkpoint, and
	returns B's handle; A is terminal while B is still pending; B is then released and completes
	with its own result: B's outcome is independent of A's."
	script := ScheduleScript named: #creatorTerminatesWhileChildPending.
	script checkpoint: #childHold for: #child.
	script checkpoint: #releaseChild.
	script order: #releaseChild before: #childHold.
	self runSchedule: script during: [
		creator := Task execute: [
			[ Processor activeProcess name: 'child'. Checkpoint reach: #childHold. 42 ] future ].
		child := creator observation value.
		self assert: creator observation isCompleted.
		self assert: child class == Future.
		self assert: child isPending.
		Checkpoint reach: #releaseChild.
		self assert: 42 equals: child value ].
	self assert: child isCompleted.
	self assert: creator observation isCompleted
]

{ #category : #tests }
ConformanceConcurrencyTest >> testChildCompletesBeforeCreatorTerminates [
	<conforms: 'C-6-002'>
	| script var creator var child |
	"Companion §6 'independent children surviving creator termination', order 2 (the control):
	B completes before A returns B's handle — A holds at #creatorReturns until B arrived at
	#childDone — and A still terminates normally; the child's outcome is the same in both
	orders."
	script := ScheduleScript named: #childCompletesBeforeCreatorTerminates.
	script checkpoint: #childDone for: #child.
	script checkpoint: #creatorReturns for: #creator.
	script order: #childDone before: #creatorReturns.
	self runSchedule: script during: [
		creator := Task execute: [
			| handle |
			Processor activeProcess name: 'creator'.
			handle := [ Processor activeProcess name: 'child'. Checkpoint reach: #childDone. 42 ] future.
			Checkpoint reach: #creatorReturns.
			handle ].
		child := creator observation value.
		self assert: creator observation isCompleted.
		self settle: child.
		self assert: child isCompleted.
		self assert: 42 equals: child value ].
	self assert: 42 equals: child value
]

{ #category : #tests }
ConformanceConcurrencyTest >> testObservingACancelledProducerSignalsAConditionNotACancellation [
	<conforms: 'F-34.3-213'>
	| task cancelled description unhandled unhandledFuture second receiver producer |
	"§34.3 'value, join, and a transfer claim on a cancelled independent producer signaling the
	cancelled-producer condition, which a handler may handle and which otherwise fails the
	observer without cancelling it or its own observers' (the Foundation revision of 2026-10-19;
	§9.3, §8.8, §4.19.3 as revised; ADR-011 F.3 as amended). A task the test cancelled: value,
	join and result of its observation and Task >> join signal ProducerCancelled carrying the
	description awaitOutcome answers; exception answers the condition without signalling it. An
	observer that does not handle it ends failed, not cancelled, and an observer of that observer
	meets a failure — the typed ProducerCancelled again —, never a cancellation. A claim of a
	cancelled transfer producer's endpoint signals the condition too."
	task := Task execute: [ [ true ] whileTrue: [ Processor yield ] ].
	task cancel.
	cancelled := self settle: task observation.
	description := cancelled awaitOutcome cancellationDescription.
	self assert: description == ([ cancelled value ] on: ProducerCancelled do: [ :e | e return: e cancellationDescription ]).
	self assert: #join equals: ([ cancelled join ] on: ProducerCancelled do: [ :e | e return: #join ]).
	self assert: #result equals: ([ cancelled result ] on: ProducerCancelled do: [ :e | e return: #result ]).
	self assert: #taskJoin equals: ([ task join ] on: ProducerCancelled do: [ :e | e return: #taskJoin ]).
	self assert: (cancelled exception isKindOf: ProducerCancelled).
	self assert: cancelled exception cancellationDescription == description.
	unhandled := Task execute: [ cancelled value. #unreachable ].
	unhandledFuture := self settle: unhandled observation.
	self assert: unhandledFuture awaitOutcome isFailed.
	self deny: unhandledFuture awaitOutcome isCancelled.
	self assert: #ProducerCancelled equals: unhandledFuture awaitOutcome failureDescription className.
	second := Task execute: [ [ unhandledFuture value ] on: Error do: [ :e | e return: e class name ] ].
	self assert: #ProducerCancelled equals: (self settle: second observation) value.
	receiver := TransferReceiver new.
	producer := Task execute: [ [ true ] whileTrue: [ Processor yield ] ] transferTo: receiver.
	producer cancel.
	[ receiver isCancelled ] whileFalse: [ Processor yield ].
	self assert: #claim equals: ([ receiver claim ] on: ProducerCancelled do: [ :e | e return: #claim ])
]

{ #category : #tests }
ConformanceConcurrencyTest >> testAnObserversOwnCancellationIsDeliveredAsCancellation [
	<conforms: 'F-34.3-214'>
	| task cancelled flag log observer |
	"§34.3 'cancellation directed at an observer, pending when it observes a cancelled producer,
	being delivered as the observer's own cancellation' (the Foundation revision of 2026-10-19;
	§9.3 as revised, §8.3). The producer is cancelled; the observer starts, then waits for a flag
	the test sets only after cancelling it, then asks the cancelled producer for its value. Its own
	cancellation is delivered — at a wait, or at the observation in preference to the
	cancelled-producer condition —: the statement after value never runs, its ensure: block runs,
	and it ends cancelled, not failed."
	task := Task execute: [ [ true ] whileTrue: [ Processor yield ] ].
	task cancel.
	cancelled := self settle: task observation.
	flag := SharedStorage size: 1 initial: 0.
	log := SharedStorage size: 3 initial: nil.
	observer := Task execute: [
		[ log at: 1 put: #started.
		  [ (flag at: 1) = 0 ] whileTrue: [ Processor yield ].
		  cancelled value.
		  log at: 2 put: #afterTheValue ]
			ensure: [ log at: 3 put: #observerUnwound ] ].
	[ (log at: 1) isNil ] whileTrue: [ Processor yield ].
	observer cancel.
	flag at: 1 put: 1.
	self settle: observer observation.
	self assert: observer observation isCancelled.
	self deny: observer observation isFailed.
	self assert: (log at: 2) isNil.
	self assert: #observerUnwound equals: (log at: 3)
]
