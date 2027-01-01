"I am the class of the global Processor, the application-visible face of the scheduler
(spec §27). Processor activeProcess answers the Process owning the current logical execution
(§5.2); yield is a scheduling safe point and a cancellation point (§8.2); checkCancellation is
the explicit cancellation point of §8.2 (ADR-011 A.1): a pending cancellation request is
delivered there, running the ensure: blocks and terminating the process. Everything that
schedules, parks or helps is runtime machinery behind the primitives; diagnostics about physical
workers belong to RuntimeDiagnostics (§31), not here. A facility of the system, I am my own deep
copy (deepCopyInto:, deepCopiesBySnapshot; D180)."
Class {
	#name : #ProcessorScheduler,
	#superclass : #IdentityObject,
	#category : 'Kernel-Processes'
}

{ #category : #accessing }
ProcessorScheduler >> activeProcess [
	"The Process executing the current logical execution; stable across migration and
	helping (§5.3), and the invoking process inside a safe callable (§6.9.5)."
	<primitive: #activeProcess>
	self primitiveFailed
]

{ #category : #scheduling }
ProcessorScheduler >> yield [
	"Give other runnable processes a chance to run; a cancellation point. With one process it
	returns immediately."
	<primitive: #processYield>
	self primitiveFailed
]

{ #category : #scheduling }
ProcessorScheduler >> checkCancellation [
	"An explicit cancellation point (§8.2): deliver a pending cancellation request to the
	current process now (unless masked); answer the receiver otherwise."
	<primitive: #processCheckCancellation>
	self primitiveFailed
]

{ #category : #events }
ProcessorScheduler >> eventCount [
	"The active process's event count (slice WS-K89; ADR-011 B.1 as amended): how many signals it was sent — a publication into a cell it watches (SharedReference >> watchAt:), its host's input (manytalk mcp's line channel). Read it before looking at the inputs, and wait with awaitEventAfter:forMillis: when nothing is to be done. Fails outside the scheduler."
	<primitive: #processEventCount>
	self primitiveFailed
]

{ #category : #events }
ProcessorScheduler >> awaitEventAfter: aCount forMillis: someMillis [
	"Wait until the active process's event count is no longer aCount — true — or someMillis passed on the scheduler's clock — false —, parked meanwhile (wait kind #sleep, a cancellation point; slice WS-K89): the wait without polling of a process that read aCount (eventCount) before it found nothing to do among its inputs, so that a signal after that look ends it at once and none is lost. Fails outside the scheduler, for arguments that are no non-negative SmallIntegers, and inside a transaction (TransactionEffectError)."
	<primitive: #processAwaitEvent>
	self primitiveFailed
]

{ #category : #events }
ProcessorScheduler >> awaitEventAfter: aCount for: aSymbol of: aSharedReference [
	"As awaitEventAfter:forMillis:, without a deadline, for a change of aSharedReference's storage that the active process watches (SharedReference >> watchAt:): wait kind #change, a cancellation point. Nobody but a process changes a shared storage. So if every process waits, this is part of the deadlock, and its report says aSymbol, such as #'an element of a SharedQueue', and the identityHash of aSharedReference. Whoever waits for its host's input too takes awaitEventAfter:forMillis:. Answers true."
	<primitive: #processAwaitEvent>
	self primitiveFailed
]

{ #category : #events }
ProcessorScheduler >> unwatchAll [
	"Withdraw every registration of the active process as a watcher (SharedReference >> watchAt:). Answers how many there were."
	<primitive: #processUnwatchAll>
	self primitiveFailed
]

{ #category : #printing }
ProcessorScheduler >> printOn: aStream [
	aStream nextPutAll: 'Processor'
]

{ #category : #copying }
ProcessorScheduler >> deepCopyInto: copies [
	"The global Processor, a facility of the system whose identity is its meaning: my own deep copy
	(D180), as the protocol objects and the Kernel-Shared facilities are."
	^ self
]

{ #category : #copying }
ProcessorScheduler >> deepCopiesBySnapshot [
	"I am my own deep copy (deepCopyInto:), whoever may write me: deepCopy answers me as myself and
	never reads me (IdentityObject >> deepCopiesBySnapshot; D174 (3), D180)."
	^ false
]
