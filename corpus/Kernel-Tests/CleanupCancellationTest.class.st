"A cancellation and the cleanup of ensure: (spec §8.3-§8.5; ADR-003's notes of slice WS-EN): once
the protected block has been entered its cleanup runs, once and whole, wherever the request arrives.
The runtime masks the cancellation while a cleanup runs, on both of its paths: the unwinder's, after
an error, a non-local return or a delivered cancellation, and the normal one, where ensure: itself
evaluates the cleanup after its receiver completed. Before the slice the normal path was not masked:
a request that arrived with the receiver's last send skipped the cleanup, and one that arrived in
the cleanup cut it off. ifCurtailed: evaluates nothing once its receiver completed.

Once a cancellation is accepted, the handlers of the process end (§8.3; ADR-003's notes of slice
NF1): an error of a cleanup reaches those alone that the cleanup established, and a completion of an
exception whose handler was running signals CannotReturn. An error that leaves the cleanup takes the
cancelled outcome's place: the remaining cleanups run, and the process ends as a failure that retains
the cancellation, through every scope and transaction it leaves (§8.7, §8.9). A non-local return out
of a cleanup ends that cleanup alone.

The place of a request is the same under either executor, whatever the seed, unless a test says
otherwise. Most tasks ask for their own cancellation, through the capability the test hands them in
the first element of a shared log. A transaction requests none: its task says at a checkpoint where
it is and spins there until the test's request is delivered. A few other tasks do the same, or wait
in their join. The log's second element is the trace, a decimal number whose digits are the places
passed: 1 the protected block, 2 the cleanup's begin, 3 its end, 4 the statement after the ensure:,
5 a place a test names, a handler in the tests of an accepted cancellation, 6 a place no test
reaches, 7 to 9 further places a test names. Spawned blocks reach no state of the test case, which
is process-owned."
Class {
	#name : #CleanupCancellationTest,
	#superclass : #TestCase,
	#instVars : [ 'tasks' ],
	#category : 'Kernel-Tests'
}

{ #category : #fixture }
CleanupCancellationTest class >> note: aDigit in: aLog [
	"Append aDigit to the trace."
	aLog at: 2 put: (aLog at: 2) * 10 + aDigit
]

{ #category : #fixture }
CleanupCancellationTest class >> startIn: aLog [
	"Wait until the test has handed the task its own cancellation capability."
	[ (aLog at: 1) isNil ] whileTrue: [ Processor yield ]
]

{ #category : #fixture }
CleanupCancellationTest class >> returnFromTheCleanupIn: aLog [
	"Leave through a non-local return of the cleanup, a request pending."
	[ self note: 1 in: aLog. (aLog at: 1) cancel ] ensure: [ self note: 2 in: aLog. ^ #returned ].
	^ #late
]

{ #category : #fixture }
CleanupCancellationTest class >> cancelIn: aLog [
	"Request the task's own cancellation and reach a cancellation point: it is accepted here."
	self note: 1 in: aLog.
	(aLog at: 1) cancel.
	self note: 6 in: aLog
]

{ #category : #fixture }
CleanupCancellationTest class >> cancelTheOwnerIn: aLog [
	"In a child: request the owner's cancellation, which its join accepts and passes on to the
	child, and spin until it is delivered."
	self note: 1 in: aLog.
	(aLog at: 1) cancel.
	[ true ] whileTrue: [ Processor yield ]
]

{ #category : #fixture }
CleanupCancellationTest class >> spinAt: aCheckpoint [
	"In a transaction, which requests no cancellation: say where the test is to make the request
	and spin until it is delivered."
	Checkpoint reach: aCheckpoint.
	[ true ] whileTrue: [ Processor yield ]
]

{ #category : #fixture }
CleanupCancellationTest class >> leave: anException by: aSymbol [
	"Leave the running handler of anException as aSymbol says; #end falls off its end."
	aSymbol == #return ifTrue: [ anException return: 7 ].
	aSymbol == #retry ifTrue: [ anException retry ].
	aSymbol == #retryUsing ifTrue: [ anException retryUsing: [ 7 ] ].
	aSymbol == #resume ifTrue: [ anException resume: 7 ].
	aSymbol == #pass ifTrue: [ anException pass ].
	aSymbol == #outer ifTrue: [ anException outer ].
	aSymbol == #signal ifTrue: [ anException signal ].
	^ 7
]

{ #category : #fixture }
CleanupCancellationTest class >> afterACleanup: aSymbol in: aLog [
	"A cleanup between two others: it ends normally, handles an error of its own, or fails."
	self note: 8 in: aLog.
	aSymbol == #inside ifTrue: [ [ 1 / 0 ] on: ZeroDivide do: [ :e | e return: nil ] ].
	aSymbol == #outside ifTrue: [ 1 / 0 ]
]

{ #category : #fixture }
CleanupCancellationTest class >> spinIn: aSymbol at: aCheckpoint failing: aBoolean [
	"Spin until cancelled in a facility, whose cleanup fails or does not."
	| body |
	body := [ [ self spinAt: aCheckpoint ] ensure: [ aBoolean ifTrue: [ Error signal: 'inside' ] ] ].
	aSymbol == #scope ifTrue: [ TaskScope run: [ :scope | body value ] ].
	aSymbol == #transaction ifTrue: [ Transaction atomic: body ].
	aSymbol == #layer ifTrue: [ Transaction atomic: [ Transaction atomicNested: body ] ]
]

{ #category : #fixture }
CleanupCancellationTest class >> failALayerAt: aCheckpoint [
	"In a transaction: a layer is cancelled and its cleanup fails. The transaction's handler for the
	layer's failure is not asked."
	[ Transaction atomicNested: [ [ self spinAt: aCheckpoint ] ensure: [ Error signal ] ] ]
		on: Error do: [ :e | e return: nil ]
]

{ #category : #fixture }
CleanupCancellationTest class >> failAScopeIn: aLog [
	"Run a scope whose child completes and whose body fails."
	TaskScope run: [ :scope |
		scope fork: [ CleanupCancellationTest note: 8 in: aLog ].
		scope join.
		Error signal: 'in the scope' ]
]

{ #category : #fixture }
CleanupCancellationTest class >> failAndHandleAnotherLayer [
	"In a transaction: another layer fails, and its failure is handled."
	[ Transaction atomicNested: [ 1 / 0 ] ] on: ZeroDivide do: [ :e | e return: nil ]
]

{ #category : #fixture }
CleanupCancellationTest class >> awaitAConflictOn: aCell at: aCheckpoint [
	"In a transaction: say that aCell has been read and look until the test's write of it conflicts."
	| seen |
	seen := aCell at: 1.
	Checkpoint reach: aCheckpoint.
	[ (aCell at: 1) = seen ] whileTrue: [ Processor yield ]
]

{ #category : #fixture }
CleanupCancellationTest class >> returnFromACancellationsCleanupIn: aLog [
	[ self cancelIn: aLog ] ensure: [ self note: 2 in: aLog. ^ #returned ].
	^ #late
]

{ #category : #fixture }
CleanupCancellationTest class >> failAndReturnInACancellationsCleanupIn: aLog [
	"The return is executed in a cleanup that the error runs after it has escaped the cancellation's."
	[ self cancelIn: aLog ] ensure: [
		self note: 2 in: aLog.
		[ Error signal: 'inside' ] ensure: [ self note: 8 in: aLog. ^ self ].
		self note: 3 in: aLog ].
	self note: 4 in: aLog
]

{ #category : #fixture }
CleanupCancellationTest class >> returnThroughAScopeIn: aLog [
	"Leave a cancellation's cleanup through a non-local return out of the scope around it."
	TaskScope run: [ :scope |
		scope fork: [ [ true ] whileTrue: [ Processor yield ] ].
		[ self cancelIn: aLog ] ensure: [ self note: 2 in: aLog. ^ #returned ] ].
	^ #late
]

{ #category : #fixture }
CleanupCancellationTest class >> returnThroughATransactionIn: aLog [
	"Leave a cancellation's cleanup through a non-local return out of a transaction it runs."
	[ self cancelIn: aLog ] ensure: [
		self note: 2 in: aLog.
		Transaction atomic: [ aLog at: 3 put: #published. ^ #returned ] ].
	^ #late
]

{ #category : #fixture }
CleanupCancellationTest class >> returnOutOfATransactionCancelledAt: aCheckpoint in: aLog [
	Transaction atomic: [
		aLog at: 3 put: #published.
		[ self spinAt: aCheckpoint ] ensure: [ ^ #returned ] ].
	^ #late
]

{ #category : #fixture }
CleanupCancellationTest >> setUp [
	tasks := OrderedCollection new
]

{ #category : #fixture }
CleanupCancellationTest >> tearDown [
	"A test that is cancelled itself leaves no task that waits for it (§8.2)."
	tasks do: [ :each | each cancel ]
]

{ #category : #fixture }
CleanupCancellationTest >> start: aBlock [
	"Answer a new task of aBlock, which tearDown cancels. A cancellation of the test waits while the
	task is started and recorded (§8.4)."
	| var task |
	[ ] ensure: [
		task := Task execute: aBlock.
		tasks add: task ].
	^ task
]

{ #category : #fixture }
CleanupCancellationTest >> newCheckpoint [
	"A checkpoint of this run's own."
	^ ('cleanupCancellation' , (Array new: 1) objectId printString) asSymbol
]

{ #category : #fixture }
CleanupCancellationTest >> outcomeOf: aTask cancelledAt: aCheckpoint [
	"Cancel aTask once it spins at aCheckpoint and answer its outcome."
	Checkpoint await: aCheckpoint.
	aTask cancel.
	^ aTask observation awaitOutcome
]

{ #category : #fixture }
CleanupCancellationTest >> newLog [
	"A log: no capability yet, an empty trace, a free element."
	| log |
	log := SharedStorage size: 3 initial: nil.
	log at: 2 put: 0.
	^ log
]

{ #category : #fixture }
CleanupCancellationTest >> outcomeOf: aTask in: aLog [
	"Hand aTask its cancellation capability and answer its outcome once it has settled."
	aLog at: 1 put: aTask cancellation.
	^ aTask observation awaitOutcome
]

{ #category : #fixture }
CleanupCancellationTest >> failureIn: anOutcome [
	"The description in the outcome of a process that failed while its cancellation was under way,
	which it retains (§8.9)."
	self assert: anOutcome isFailed.
	self assert: anOutcome failureDescription retainsCancellation.
	^ anOutcome failureDescription
]

{ #category : #fixture }
CleanupCancellationTest >> failureOf: aTask in: aLog [
	"Hand aTask its cancellation capability; it fails in the cleanup of its cancellation."
	^ self failureIn: (self outcomeOf: aTask in: aLog)
]

{ #category : #fixture }
CleanupCancellationTest >> failureOf: aTask cancelledAt: aCheckpoint [
	"Cancel aTask once it spins at aCheckpoint; it fails in the cleanup of its cancellation."
	^ self failureIn: (self outcomeOf: aTask cancelledAt: aCheckpoint)
]

{ #category : #tests }
CleanupCancellationTest >> testARequestWithTheLastSendOfTheReceiver [
	"No send lies between the request and the receiver's normal end: the request is delivered after
	the cleanup, at the first send that follows the ensure:."
	| log task |
	log := self newLog.
	task := self start: [
		CleanupCancellationTest startIn: log.
		[ CleanupCancellationTest note: 1 in: log. (log at: 1) cancel ] ensure: [
			CleanupCancellationTest note: 2 in: log.
			CleanupCancellationTest note: 3 in: log ].
		CleanupCancellationTest note: 4 in: log ].
	self assert: (self outcomeOf: task in: log) isCancelled.
	self assert: 123 equals: (log at: 2)
]

{ #category : #tests }
CleanupCancellationTest >> testARequestInTheCleanupAfterANormalEnd [
	<conforms: 'F-34.3-680'>
	"Repeated requests do not interrupt it either, and an explicit check returns (§8.4)."
	| log task |
	log := self newLog.
	task := self start: [
		CleanupCancellationTest startIn: log.
		[ CleanupCancellationTest note: 1 in: log ] ensure: [
			CleanupCancellationTest note: 2 in: log.
			(log at: 1) cancel.
			(log at: 1) cancel.
			Processor checkCancellation.
			CleanupCancellationTest note: 3 in: log ].
		CleanupCancellationTest note: 4 in: log ].
	self assert: (self outcomeOf: task in: log) isCancelled.
	self assert: 123 equals: (log at: 2)
]

{ #category : #tests }
CleanupCancellationTest >> testARequestInTheCleanupAfterAnError [
	"The unwinder's path: masked since M1."
	| log task |
	log := self newLog.
	task := self start: [
		CleanupCancellationTest startIn: log.
		[ [ CleanupCancellationTest note: 1 in: log. Error signal ] ensure: [
			CleanupCancellationTest note: 2 in: log.
			(log at: 1) cancel.
			CleanupCancellationTest note: 3 in: log ] ]
				on: Error do: [ :e | e return: nil ].
		CleanupCancellationTest note: 4 in: log ].
	self assert: (self outcomeOf: task in: log) isCancelled.
	self assert: 123 equals: (log at: 2)
]

{ #category : #tests }
CleanupCancellationTest >> testARequestAheadOfASendOfTheReceiver [
	"The request is delivered inside the receiver, whose unwinding runs the cleanup."
	| log task |
	log := self newLog.
	task := self start: [
		CleanupCancellationTest startIn: log.
		[ CleanupCancellationTest note: 1 in: log.
		  (log at: 1) cancel.
		  CleanupCancellationTest note: 5 in: log ] ensure: [
			CleanupCancellationTest note: 2 in: log.
			CleanupCancellationTest note: 3 in: log ].
		CleanupCancellationTest note: 4 in: log ].
	self assert: (self outcomeOf: task in: log) isCancelled.
	self assert: 123 equals: (log at: 2)
]

{ #category : #tests }
CleanupCancellationTest >> testIfCurtailedIsNotCurtailedByARequestWithItsReceiversLastSend [
	"The receiver completed: the request is delivered after ifCurtailed: has answered."
	| log task |
	log := self newLog.
	task := self start: [
		CleanupCancellationTest startIn: log.
		[ CleanupCancellationTest note: 1 in: log. (log at: 1) cancel ] ifCurtailed: [
			CleanupCancellationTest note: 2 in: log ].
		CleanupCancellationTest note: 4 in: log ].
	self assert: (self outcomeOf: task in: log) isCancelled.
	self assert: 1 equals: (log at: 2)
]

{ #category : #tests }
CleanupCancellationTest >> testIfCurtailedRunsWhenTheReceiverIsCancelled [
	| log task |
	log := self newLog.
	task := self start: [
		CleanupCancellationTest startIn: log.
		[ CleanupCancellationTest note: 1 in: log.
		  (log at: 1) cancel.
		  CleanupCancellationTest note: 5 in: log ] ifCurtailed: [
			CleanupCancellationTest note: 2 in: log.
			CleanupCancellationTest note: 3 in: log ].
		CleanupCancellationTest note: 4 in: log ].
	self assert: (self outcomeOf: task in: log) isCancelled.
	self assert: 123 equals: (log at: 2)
]

{ #category : #tests }
CleanupCancellationTest >> testARequestInTheBlockOfIfCurtailed [
	| log task |
	log := self newLog.
	task := self start: [
		CleanupCancellationTest startIn: log.
		[ [ CleanupCancellationTest note: 1 in: log. Error signal ] ifCurtailed: [
			CleanupCancellationTest note: 2 in: log.
			(log at: 1) cancel.
			CleanupCancellationTest note: 3 in: log ] ]
				on: Error do: [ :e | e return: nil ].
		CleanupCancellationTest note: 4 in: log ].
	self assert: (self outcomeOf: task in: log) isCancelled.
	self assert: 123 equals: (log at: 2)
]

{ #category : #tests }
CleanupCancellationTest >> testACleanupInsideACleanup [
	"The inner cleanup's end lowers the mask by its own share alone: the outer cleanup goes on."
	| log task |
	log := self newLog.
	task := self start: [
		CleanupCancellationTest startIn: log.
		[ CleanupCancellationTest note: 1 in: log ] ensure: [
			[ CleanupCancellationTest note: 2 in: log. (log at: 1) cancel ] ensure: [
				CleanupCancellationTest note: 5 in: log ].
			CleanupCancellationTest note: 3 in: log ].
		CleanupCancellationTest note: 4 in: log ].
	self assert: (self outcomeOf: task in: log) isCancelled.
	self assert: 1253 equals: (log at: 2)
]

{ #category : #tests }
CleanupCancellationTest >> testTheRequestIsDeliveredOnceTheMaskFallsAndRunsTheOuterCleanup [
	"The first send after the inner ensure: accepts the request, inside the outer receiver, whose
	cleanup is still pending: the unwinder runs it."
	| log task |
	log := self newLog.
	task := self start: [
		CleanupCancellationTest startIn: log.
		[ [ CleanupCancellationTest note: 1 in: log. (log at: 1) cancel ] ensure: [
			CleanupCancellationTest note: 5 in: log ].
		  CleanupCancellationTest note: 4 in: log ] ensure: [
			CleanupCancellationTest note: 2 in: log.
			CleanupCancellationTest note: 3 in: log ].
		CleanupCancellationTest note: 4 in: log ].
	self assert: (self outcomeOf: task in: log) isCancelled.
	self assert: 1523 equals: (log at: 2)
]

{ #category : #tests }
CleanupCancellationTest >> testTheEndOfAnInnerCleanupCompletesTheOuterReceiver [
	"The inner ensure: is the outer receiver's last expression: the mask passes from one cleanup to
	the next, no send between them."
	| log task |
	log := self newLog.
	task := self start: [
		CleanupCancellationTest startIn: log.
		[ [ CleanupCancellationTest note: 1 in: log. (log at: 1) cancel ] ensure: [
			CleanupCancellationTest note: 5 in: log ] ] ensure: [
				CleanupCancellationTest note: 2 in: log.
				CleanupCancellationTest note: 3 in: log ].
		CleanupCancellationTest note: 4 in: log ].
	self assert: (self outcomeOf: task in: log) isCancelled.
	self assert: 1523 equals: (log at: 2)
]

{ #category : #tests }
CleanupCancellationTest >> testANonLocalReturnOutOfTheCleanup [
	"The mask falls with the frames the return leaves: the caller's next send accepts the request."
	| log task |
	log := self newLog.
	task := self start: [ | answer |
		CleanupCancellationTest startIn: log.
		answer := CleanupCancellationTest returnFromTheCleanupIn: log.
		log at: 3 put: answer.
		CleanupCancellationTest note: 4 in: log ].
	self assert: (self outcomeOf: task in: log) isCancelled.
	self assert: 12 equals: (log at: 2).
	self assert: (log at: 3) isNil
]

{ #category : #tests }
CleanupCancellationTest >> testAnErrorInTheCleanupHandledOutside [
	"The handler runs above the signal, the mask still up; its return drops the ensure: and the
	request is delivered at the next send."
	| log task |
	log := self newLog.
	task := self start: [
		CleanupCancellationTest startIn: log.
		[ [ CleanupCancellationTest note: 1 in: log. (log at: 1) cancel ] ensure: [
			CleanupCancellationTest note: 2 in: log.
			Error signal.
			CleanupCancellationTest note: 3 in: log ] ]
				on: Error do: [ :e | CleanupCancellationTest note: 5 in: log. e return: nil ].
		CleanupCancellationTest note: 4 in: log ].
	self assert: (self outcomeOf: task in: log) isCancelled.
	self assert: 125 equals: (log at: 2)
]

{ #category : #tests }
CleanupCancellationTest >> testAnErrorInTheCleanupHandledInside [
	"§8.3: a cleanup may establish handlers for its own exceptions; it goes on after them."
	| log task |
	log := self newLog.
	task := self start: [
		CleanupCancellationTest startIn: log.
		[ CleanupCancellationTest note: 1 in: log. (log at: 1) cancel ] ensure: [
			CleanupCancellationTest note: 2 in: log.
			[ Error signal ] on: Error do: [ :e | e return: nil ].
			CleanupCancellationTest note: 3 in: log ].
		CleanupCancellationTest note: 4 in: log ].
	self assert: (self outcomeOf: task in: log) isCancelled.
	self assert: 123 equals: (log at: 2)
]

{ #category : #tests }
CleanupCancellationTest >> testAnUnhandledErrorInTheCleanupFailsTheTask [
	"§8.5: a request does not erase a failure, and it was not accepted before the error ended the
	task."
	| log task |
	log := self newLog.
	task := self start: [
		CleanupCancellationTest startIn: log.
		[ CleanupCancellationTest note: 1 in: log. (log at: 1) cancel ] ensure: [
			CleanupCancellationTest note: 2 in: log.
			Error signal: 'from the cleanup'.
			CleanupCancellationTest note: 3 in: log ].
		CleanupCancellationTest note: 4 in: log ].
	self assert: (self outcomeOf: task in: log) isFailed.
	self assert: 12 equals: (log at: 2)
]

{ #category : #tests }
CleanupCancellationTest >> testARetryOutOfTheCleanup [
	"The handler retries: the ensure: leaves, the mask with it, and the request is delivered at the
	protected block's second evaluation, before it does anything."
	| log task |
	log := self newLog.
	task := self start: [
		CleanupCancellationTest startIn: log.
		[ [ CleanupCancellationTest note: 1 in: log. (log at: 1) cancel ] ensure: [
			CleanupCancellationTest note: 2 in: log.
			Error signal.
			CleanupCancellationTest note: 3 in: log ] ]
				on: Error do: [ :e | e retry ].
		CleanupCancellationTest note: 4 in: log ].
	self assert: (self outcomeOf: task in: log) isCancelled.
	self assert: 12 equals: (log at: 2)
]

{ #category : #tests }
CleanupCancellationTest >> testAFutureAwaitedInTheCleanup [
	"A wait in a cleanup is no cancellation point: it ends with what it waits for."
	| log task |
	log := self newLog.
	task := self start: [
		CleanupCancellationTest startIn: log.
		[ CleanupCancellationTest note: 1 in: log. (log at: 1) cancel ] ensure: [
			CleanupCancellationTest note: 2 in: log.
			log at: 3 put: [ 5 timesRepeat: [ Processor yield ]. 42 ] future value.
			CleanupCancellationTest note: 3 in: log ].
		CleanupCancellationTest note: 4 in: log ].
	self assert: (self outcomeOf: task in: log) isCancelled.
	self assert: 42 equals: (log at: 3).
	self assert: 123 equals: (log at: 2)
]

{ #category : #tests }
CleanupCancellationTest >> testAScopeJoinedInTheCleanup [
	"ADR-018 E.5: the owner is masked as the join begins, so the join leaves the request pending
	and the scope's child is not cancelled."
	| log task |
	log := self newLog.
	task := self start: [
		CleanupCancellationTest startIn: log.
		[ CleanupCancellationTest note: 1 in: log. (log at: 1) cancel ] ensure: [
			CleanupCancellationTest note: 2 in: log.
			log at: 3 put: (TaskScope run: [ :scope | | child |
				child := scope fork: [ 5 timesRepeat: [ Processor yield ]. 42 ].
				scope join.
				child value ]).
			CleanupCancellationTest note: 3 in: log ].
		CleanupCancellationTest note: 4 in: log ].
	self assert: (self outcomeOf: task in: log) isCancelled.
	self assert: 42 equals: (log at: 3).
	self assert: 123 equals: (log at: 2)
]

{ #category : #tests }
CleanupCancellationTest >> testASiblingsFailureInTheCleanup [
	"ADR-018 E.4: a fork's failure cancels its siblings through the scope's word, which delivery
	does not clear. A sibling in its cleanup ends it first and is cancelled after it."
	| log |
	log := self newLog.
	self
		should: [ TaskScope run: [ :scope |
			scope fork: [
				[ CleanupCancellationTest note: 1 in: log ] ensure: [
					CleanupCancellationTest note: 2 in: log.
					log at: 1 put: #inTheCleanup.
					50 timesRepeat: [ Processor yield ].
					CleanupCancellationTest note: 3 in: log ].
				[ true ] whileTrue: [ Processor yield ] ].
			scope fork: [ CleanupCancellationTest startIn: log. Error signal: 'the sibling' ].
			scope join ] ]
		raise: ScopeFailure.
	self assert: 123 equals: (log at: 2)
]

{ #category : #tests }
CleanupCancellationTest >> testAFailedCallbackInTheCleanupOfAnother [
	"The same for a parallel collection's callbacks: every element that entered the receiver has run
	its cleanup when the operation's failure reaches the caller (§9.3)."
	| logs |
	logs := (1 to: 8) collect: [ :i | self newLog ].
	self
		should: [ logs asArray parallelCollect: [ :log |
			[ CleanupCancellationTest note: 1 in: log ] ensure: [
				CleanupCancellationTest note: 2 in: log.
				3 timesRepeat: [ Processor yield ].
				CleanupCancellationTest note: 3 in: log ].
			(log at: 3) isNil ifTrue: [ Error signal: 'a callback' ] ] ]
		raise: CollectionFailure.
	logs do: [ :log |
		self
			assert: (#(0 23 123) includes: (log at: 2))
			description: 'the trace ' , (log at: 2) printString ]
]

{ #category : #tests }
CleanupCancellationTest >> testAClaimInTheCleanup [
	"The claim waits for its producer and takes the unit, the request pending throughout."
	| log task |
	log := self newLog.
	task := self start: [ | receiver |
		CleanupCancellationTest startIn: log.
		receiver := TransferReceiver new.
		[ | region payload |
			5 timesRepeat: [ Processor yield ].
			region := OwnedRegion create.
			payload := region allocateDuring: [ Array with: 42 ].
			TransferResult root: payload unit: (TransferUnit define: region) ]
				futureTransferTo: receiver.
		[ CleanupCancellationTest note: 1 in: log. (log at: 1) cancel ] ensure: [
			CleanupCancellationTest note: 2 in: log.
			log at: 3 put: (receiver claim at: 1).
			CleanupCancellationTest note: 3 in: log ].
		CleanupCancellationTest note: 4 in: log ].
	self assert: (self outcomeOf: task in: log) isCancelled.
	self assert: 42 equals: (log at: 3).
	self assert: 123 equals: (log at: 2)
]

{ #category : #tests }
CleanupCancellationTest >> testAnEnsureThatEndsTheTaskCompletesIt [
	"§8.5: a normal computation may complete before the delivery wins. No send follows the ensure:,
	so the request finds no cancellation point and the task answers its value."
	| log task outcome |
	log := self newLog.
	task := self start: [
		CleanupCancellationTest startIn: log.
		[ CleanupCancellationTest note: 1 in: log. (log at: 1) cancel. #answer ] ensure: [
			CleanupCancellationTest note: 2 in: log.
			CleanupCancellationTest note: 3 in: log ] ].
	outcome := self outcomeOf: task in: log.
	self assert: outcome isSucceeded.
	self assert: #answer equals: outcome result.
	self assert: 123 equals: (log at: 2)
]

{ #category : #tests }
CleanupCancellationTest >> testARequestFromOutsideNeverPartsACleanupFromItsReceiver [
	"The request comes from another process, at no fixed place: a task that entered the receiver has
	run its cleanup, once and whole, however it ended."
	1 to: 40 do: [ :i | | log task trace |
		log := self newLog.
		task := self start: [
			[ CleanupCancellationTest note: 1 in: log.
			  i \\ 7 timesRepeat: [ log at: 3 put: i ] ] ensure: [
				CleanupCancellationTest note: 2 in: log.
				i \\ 5 timesRepeat: [ log at: 3 put: i ].
				CleanupCancellationTest note: 3 in: log ].
			CleanupCancellationTest note: 4 in: log ].
		i \\ 4 timesRepeat: [ Processor yield ].
		task cancel.
		task observation awaitOutcome.
		trace := log at: 2.
		self assert: (#(0 23 123 1234) includes: trace) description: 'the trace ' , trace printString ]
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testNoHandlerOutsideTheCleanupIsAsked [
	<conforms: 'F-34.3-675'>
	"§8.3: the handlers the task had established end when the cancellation is accepted. An error of a
	cleanup is offered to none of them; the cleanup further out runs once, and the task ends as a
	failure that retains the cancellation (§8.5, §8.9)."
	| log task |
	log := self newLog.
	task := self start: [
		CleanupCancellationTest startIn: log.
		[ [ [ CleanupCancellationTest cancelIn: log ] ensure: [
			CleanupCancellationTest note: 2 in: log.
			Error signal: 'from the cleanup'.
			CleanupCancellationTest note: 3 in: log ] ]
				ensure: [ CleanupCancellationTest note: 8 in: log ] ]
				on: Error do: [ :e | CleanupCancellationTest note: 5 in: log. e return: nil ].
		CleanupCancellationTest note: 4 in: log ].
	self assert: 'from the cleanup' equals: (self failureOf: task in: log) messageText.
	self assert: 128 equals: (log at: 2)
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testAWaitInTheHandlerIsNoCancellationPoint [
	"A handler that the cleanup establishes runs above it, under its mask: like the cleanup it runs
	whole, although the task is asked for its cancellation again (§8.4)."
	| log task |
	log := self newLog.
	task := self start: [
		CleanupCancellationTest startIn: log.
		[ CleanupCancellationTest cancelIn: log ] ensure: [
			CleanupCancellationTest note: 2 in: log.
			[ Error signal ] on: Error do: [ :e |
				(log at: 1) cancel.
				log at: 3 put: [ 5 timesRepeat: [ Processor yield ]. 42 ] future value.
				CleanupCancellationTest note: 5 in: log ].
			CleanupCancellationTest note: 3 in: log ].
		CleanupCancellationTest note: 4 in: log ].
	self assert: (self outcomeOf: task in: log) isCancelled.
	self assert: 1253 equals: (log at: 2).
	self assert: 42 equals: (log at: 3)
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testANonLocalReturnOutOfACancellationsCleanup [
	"§8.5: an ordinary successful return does not override an accepted cancellation."
	| log task |
	log := self newLog.
	task := self start: [
		CleanupCancellationTest startIn: log.
		log at: 3 put: (CleanupCancellationTest returnFromACancellationsCleanupIn: log).
		CleanupCancellationTest note: 4 in: log ].
	self assert: (self outcomeOf: task in: log) isCancelled.
	self assert: 12 equals: (log at: 2).
	self assert: (log at: 3) isNil
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testANotificationOfTheCleanupHasItsDefaultAction [
	"§8.3, §18.1: a Notification that no handler within the cleanup accepts reaches none outside it
	either; its default action answers nil at the signal, and the cleanup goes on to its end."
	| log task |
	log := self newLog.
	task := self start: [
		CleanupCancellationTest startIn: log.
		[ [ CleanupCancellationTest cancelIn: log ] ensure: [
			CleanupCancellationTest note: 2 in: log.
			log at: 3 put: Notification new signal isNil.
			CleanupCancellationTest note: 3 in: log ] ]
				on: Notification do: [ :e | CleanupCancellationTest note: 5 in: log. e resume: 7 ].
		CleanupCancellationTest note: 4 in: log ].
	self assert: (self outcomeOf: task in: log) isCancelled.
	self assert: 123 equals: (log at: 2).
	self assert: (log at: 3)
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testTheCleanupOfAHandlerFindsItsExceptionNotActive [
	<conforms: 'F-34.3-676'>
	"§8.3: the cancellation is accepted in a handler, which ends there. Its cleanup still holds the
	exception; every completion and every forwarding of it signals CannotReturn at the send, the
	signal point does not go on, and the task ends as cancelled when the cleanup handles that error."
	#(#return #retry #retryUsing #resume #pass #outer) do: [ :way | | log task |
		log := self newLog.
		task := self start: [
			CleanupCancellationTest startIn: log.
			[ Warning new signal. CleanupCancellationTest note: 6 in: log ]
				on: Warning do: [ :e |
					CleanupCancellationTest note: 5 in: log.
					[ CleanupCancellationTest cancelIn: log ] ensure: [
						CleanupCancellationTest note: 2 in: log.
						[ CleanupCancellationTest leave: e by: way. CleanupCancellationTest note: 6 in: log ]
							on: CannotReturn do: [ :c |
								CleanupCancellationTest note: 7 in: log.
								c return: nil ].
						CleanupCancellationTest note: 3 in: log ] ].
			CleanupCancellationTest note: 4 in: log ].
		self assert: (self outcomeOf: task in: log) isCancelled description: way.
		self assert: 51273 equals: (log at: 2) ]
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testAnUnhandledCompletionInTheCleanupFailsTheProcess [
	"§8.3: where the cleanup does not handle the CannotReturn of such an operation, it 'escapes the cleanup
	like any failure, and the execution ends as a failure'."
	#(#return #retry #retryUsing #resume #pass #outer) do: [ :way | | log task outcome |
		log := self newLog.
		task := self start: [
			CleanupCancellationTest startIn: log.
			[ Warning new signal ] on: Warning do: [ :e |
				[ CleanupCancellationTest cancelIn: log ] ensure: [
					CleanupCancellationTest note: 2 in: log.
					CleanupCancellationTest leave: e by: way.
					CleanupCancellationTest note: 6 in: log ] ].
			CleanupCancellationTest note: 4 in: log ].
		outcome := self outcomeOf: task in: log.
		self assert: outcome isFailed description: way.
		self assert: 'CannotReturn' equals: outcome failureDescription className asString.
		self assert: 12 equals: (log at: 2) ]
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testTheHandlerForwards [
	"pass, outer and signal search on from a handler of the cleanup; they find none outside it."
	#(#pass #outer #signal) do: [ :way | | log task |
		log := self newLog.
		task := self start: [
			CleanupCancellationTest startIn: log.
			[ [ CleanupCancellationTest cancelIn: log ] ensure: [
				CleanupCancellationTest note: 2 in: log.
				[ Error signal: 'forwarded' ] on: Error do: [ :e |
					CleanupCancellationTest note: 5 in: log.
					CleanupCancellationTest leave: e by: way.
					CleanupCancellationTest note: 6 in: log ].
				CleanupCancellationTest note: 3 in: log ] ]
					on: Error do: [ :e | CleanupCancellationTest note: 7 in: log. e return: nil ].
			CleanupCancellationTest note: 4 in: log ].
		self assert: 'forwarded' equals: (self failureOf: task in: log) messageText.
		self assert: 125 equals: (log at: 2) ]
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testAnErrorInTheHandlerHandledFurtherOut [
	"The own error of a handler of the cleanup finds the handler further out in the same cleanup."
	| log task |
	log := self newLog.
	task := self start: [
		CleanupCancellationTest startIn: log.
		[ CleanupCancellationTest cancelIn: log ] ensure: [
			CleanupCancellationTest note: 2 in: log.
			[ [ Error signal ] on: Error do: [ :e | CleanupCancellationTest note: 5 in: log. 1 / 0 ] ]
				on: ZeroDivide do: [ :e | CleanupCancellationTest note: 7 in: log. e return: nil ].
			CleanupCancellationTest note: 3 in: log ].
		CleanupCancellationTest note: 4 in: log ].
	self assert: (self outcomeOf: task in: log) isCancelled.
	self assert: 12573 equals: (log at: 2)
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testAnUnhandledErrorInTheHandler [
	"§8.5: an exception that escapes the cleanup produces failure, one of its handler included."
	| log task |
	log := self newLog.
	task := self start: [
		CleanupCancellationTest startIn: log.
		[ [ CleanupCancellationTest cancelIn: log ] ensure: [
			CleanupCancellationTest note: 2 in: log.
			[ Error signal ] on: Error do: [ :e | CleanupCancellationTest note: 5 in: log. 1 / 0 ] ] ]
				on: ZeroDivide do: [ :e | CleanupCancellationTest note: 7 in: log. e return: nil ].
		CleanupCancellationTest note: 4 in: log ].
	self assert: #ZeroDivide equals: (self failureOf: task in: log) className.
	self assert: 125 equals: (log at: 2)
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testEveryCleanupRunsOnceAndNoHandlerForAnyError [
	"The transfer goes on from the inner cleanup to the outer ones, inside the handler's on:do: and
	outside it. Two cleanups fail: the later failure takes the earlier one's place."
	| log task |
	log := self newLog.
	task := self start: [
		CleanupCancellationTest startIn: log.
		[ [ [ [ CleanupCancellationTest cancelIn: log ] ensure: [
			CleanupCancellationTest note: 2 in: log.
			Error signal: 'the first'.
			CleanupCancellationTest note: 3 in: log ] ] ensure: [
				CleanupCancellationTest note: 8 in: log.
				Error signal: 'the second'.
				CleanupCancellationTest note: 3 in: log ] ]
					on: Error do: [ :e | CleanupCancellationTest note: 5 in: log. e return: nil ] ]
					ensure: [ CleanupCancellationTest note: 9 in: log ].
		CleanupCancellationTest note: 4 in: log ].
	self assert: 'the second' equals: (self failureOf: task in: log) messageText.
	self assert: 1289 equals: (log at: 2)
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testAnUnhandledErrorInALaterCleanup [
	"The first cleanup handles its error, the second does not: failure (§8.5)."
	| log task |
	log := self newLog.
	task := self start: [
		CleanupCancellationTest startIn: log.
		[ [ CleanupCancellationTest cancelIn: log ] ensure: [
			CleanupCancellationTest note: 2 in: log.
			[ 1 / 0 ] on: ZeroDivide do: [ :e | CleanupCancellationTest note: 5 in: log. e return: nil ] ] ]
				ensure: [ CleanupCancellationTest note: 8 in: log. Error signal: 'the later cleanup' ].
		CleanupCancellationTest note: 4 in: log ].
	self assert: 'the later cleanup' equals: (self failureOf: task in: log) messageText.
	self assert: 1258 equals: (log at: 2)
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testAFailureOfTheCleanupOutlivesLaterCleanups [
	"The first cleanup's error is unhandled. The two after it run, and it stays the task's failure
	however they end, unless an error leaves one of them, which takes its place; no handler outside
	is asked for that one either."
	#(#(#end 'the first cleanup') #(#inside 'the first cleanup') #(#outside nil)) do: [ :way | | log task failure |
		log := self newLog.
		task := self start: [
			CleanupCancellationTest startIn: log.
			[ [ [ [ CleanupCancellationTest cancelIn: log ] ensure: [
				CleanupCancellationTest note: 2 in: log.
				Error signal: 'the first cleanup' ] ]
				ensure: [ CleanupCancellationTest afterACleanup: way first in: log ] ]
				ensure: [ CleanupCancellationTest note: 9 in: log ] ]
					on: ZeroDivide do: [ :e | CleanupCancellationTest note: 5 in: log. e return: nil ].
			CleanupCancellationTest note: 4 in: log ].
		failure := self failureOf: task in: log.
		way last
			ifNil: [ self assert: #ZeroDivide equals: failure className ]
			ifNotNil: [ :text | self assert: text equals: failure messageText ].
		self assert: 1289 equals: (log at: 2) ]
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testAFailureOfTheCleanupOutlivesLaterCleanupsInAScope [
	"The same in a scope's body: the failure goes on to the scope's boundary, whose own failure has it
	as its cause. The handler outside the scope is not asked for that one either (§8.9)."
	| log task failure |
	log := self newLog.
	task := self start: [
		CleanupCancellationTest startIn: log.
		[ TaskScope run: [ :scope |
			[ [ [ CleanupCancellationTest cancelIn: log ] ensure: [
				CleanupCancellationTest note: 2 in: log.
				Error signal: 'the first cleanup' ] ]
				ensure: [ CleanupCancellationTest note: 8 in: log ] ]
				ensure: [ CleanupCancellationTest afterACleanup: #inside in: log ].
			CleanupCancellationTest note: 6 in: log ] ]
				on: ScopeFailure do: [ :e | CleanupCancellationTest note: 7 in: log. e return: nil ].
		CleanupCancellationTest note: 4 in: log ].
	failure := self failureOf: task in: log.
	self assert: #ScopeFailure equals: failure className.
	self assert: 'the first cleanup' equals: failure causes first messageText.
	self assert: 1288 equals: (log at: 2)
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testAFailureOfTheCleanupOutlivesLaterCleanupsInATransaction [
	"The same in a transaction and in a layer: the failure goes on to the boundary and from there on
	out of the task, past every handler, inside the transaction and outside it."
	#(#transaction #layer) do: [ :way | | log place task |
		log := self newLog.
		place := self newCheckpoint.
		task := self start: [ | body |
			body := [
				log at: 3 put: #published.
				[ [ [ CleanupCancellationTest spinAt: place ]
					ensure: [ Error signal: 'the first cleanup' ] ]
					ensure: [ log at: 1 ] ]
					ensure: [ [ 1 / 0 ] on: ZeroDivide do: [ :e | e return: nil ] ] ].
			[ way == #layer
				ifTrue: [ Transaction atomic: [
					[ Transaction atomicNested: body ]
						on: Error do: [ :e | log at: 3 put: #handled. e return: nil ] ] ]
				ifFalse: [ Transaction atomic: body ] ]
					on: Error do: [ :e | CleanupCancellationTest note: 5 in: log. e return: nil ] ].
		self assert: 'the first cleanup' equals: (self failureOf: task cancelledAt: place) messageText.
		self assert: 0 equals: (log at: 2).
		self assert: (log at: 3) isNil ]
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testACancellationGoesOnBelowABoundary [
	"A scope, a transaction and a layer whose cleanups end hand the cancellation on: the cleanup
	outside them is the cancellation's too, and a handler outside is not asked for its error."
	#(#scope #transaction #layer) do: [ :way | | log place task |
		log := self newLog.
		place := self newCheckpoint.
		task := self start: [
			[ [ CleanupCancellationTest spinIn: way at: place failing: false ] ensure: [
				CleanupCancellationTest note: 8 in: log.
				1 / 0 ] ]
					on: ZeroDivide do: [ :e | CleanupCancellationTest note: 5 in: log. e return: nil ].
			CleanupCancellationTest note: 4 in: log ].
		self assert: #ZeroDivide equals: (self failureOf: task cancelledAt: place) className.
		self assert: 8 equals: (log at: 2) ]
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testAFacilitysFailureReplacesTheOutcomeAndNotTheTransfer [
	"§8.7, §8.9: the failure of a scope, a transaction or a layer whose cancelled body left it with an
	error takes the cancelled outcome's place. The cleanup below the boundary runs once, no handler
	outside is asked, and the task ends with that failure."
	#(#scope #transaction #layer) do: [ :way | | log place task failure |
		log := self newLog.
		place := self newCheckpoint.
		task := self start: [
			[ [ CleanupCancellationTest spinIn: way at: place failing: true ]
				ensure: [ CleanupCancellationTest note: 8 in: log ] ]
				on: Error do: [ :e | CleanupCancellationTest note: 5 in: log. e return: nil ].
			CleanupCancellationTest note: 4 in: log ].
		failure := self failureOf: task cancelledAt: place.
		self
			assert: (way == #scope ifTrue: [ failure causes first ] ifFalse: [ failure ]) messageText = 'inside'
			description: way.
		self assert: 8 equals: (log at: 2) ]
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testAScopesFailureFromAnExceptionThatIsNoErrorRetainsTheCancellation [
	"§8.9: handler search for a TestFailure, no Error, passes the scope's boundary; found by nobody,
	it fails the scope, two cleanups later, and the failure tells of the cancellation too."
	| log task |
	log := self newLog.
	task := self start: [
		CleanupCancellationTest startIn: log.
		[ TaskScope run: [ :scope |
			[ [ CleanupCancellationTest cancelIn: log ] ensure: [
				CleanupCancellationTest note: 2 in: log.
				TestFailure new signal ] ]
				ensure: [ CleanupCancellationTest note: 8 in: log ] ] ]
				on: Exception do: [ :e | CleanupCancellationTest note: 5 in: log. e return: nil ] ].
	self assert: #ScopeFailure equals: (self failureOf: task in: log) className.
	self assert: 128 equals: (log at: 2)
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testAConflictAfterAFailedCleanupErasesNoCancellation [
	"§17.3: a retry does not erase a delivered cancellation. The cancellation's first cleanup fails
	and the next one meets a conflict: the failure is the discarded attempt's, the task cancelled."
	| cell log place failed task |
	cell := SharedStorage size: 1 initial: 0.
	log := self newLog.
	place := self newCheckpoint.
	failed := self newCheckpoint.
	task := self start: [
		Transaction atomic: [
			(cell at: 1) = 0 ifTrue: [
				[ [ CleanupCancellationTest spinAt: place ] ensure: [ Error signal ] ] ensure: [
					Checkpoint reach: failed.
					[ (cell at: 1) = 0 ] whileTrue: [ Processor yield ] ] ].
			log at: 3 put: #published ] ].
	Checkpoint await: place.
	task cancel.
	Checkpoint await: failed.
	cell at: 1 put: 1.
	self assert: task observation awaitOutcome isCancelled.
	self assert: (log at: 3) isNil
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testARetryDeliversTheCancellationALayersFailureReplaced [
	"§17.3: 'Retry does not erase independently delivered cancellation.' The first attempt meets a
	conflict and is retried. In the second a layer's failure takes the cancellation's place, and a
	cleanup it runs meets a conflict too. The attempt is discarded with that failure, and the
	cancellation goes on outside: no third attempt begins."
	| cell log first place left task |
	cell := SharedStorage size: 1 initial: 0.
	log := self newLog.
	first := self newCheckpoint.
	place := self newCheckpoint.
	left := self newCheckpoint.
	task := self start: [
		Transaction atomic: [
			(cell at: 1) = 0 ifTrue: [ CleanupCancellationTest awaitAConflictOn: cell at: first ].
			(cell at: 1) = 1 ifTrue: [
				[ CleanupCancellationTest failALayerAt: place ]
					ensure: [ CleanupCancellationTest awaitAConflictOn: cell at: left ] ].
			log at: 3 put: #published ] ].
	Checkpoint await: first.
	cell at: 1 put: 1.
	Checkpoint await: place.
	task cancel.
	Checkpoint await: left.
	cell at: 1 put: 2.
	self assert: task observation awaitOutcome isCancelled.
	self assert: (log at: 3) isNil
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testARetryDeliversTheReplacedCancellationOnce [
	"The cancellation that goes on after the discarded attempt runs the cleanup outside it, once; an
	error of that one fails the scope around it, whose failure retains the cancellation."
	| cell log place left task |
	cell := SharedStorage size: 1 initial: 0.
	log := self newLog.
	place := self newCheckpoint.
	left := self newCheckpoint.
	task := self start: [
		[ TaskScope run: [ :scope |
			[ Transaction atomic: [
				(cell at: 1) = 0 ifTrue: [
					[ CleanupCancellationTest failALayerAt: place ]
						ensure: [ CleanupCancellationTest awaitAConflictOn: cell at: left ] ].
				log at: 3 put: #published ] ]
				ensure: [ CleanupCancellationTest note: 2 in: log. Error signal: 'outside' ] ] ]
			on: ScopeFailure do: [ :e | CleanupCancellationTest note: 5 in: log. e return: nil ].
		CleanupCancellationTest note: 4 in: log ].
	Checkpoint await: place.
	task cancel.
	Checkpoint await: left.
	cell at: 1 put: 1.
	self assert: 'outside' equals: (self failureIn: task observation awaitOutcome) causes first messageText.
	self assert: 2 equals: (log at: 2).
	self assert: (log at: 3) isNil
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testARetriedExportDeliversTheCancellationItsFailureReplaced [
	"ADR-019 L.3: the failure of the cancellation's cleanup reads a shared field that this process
	changes before the export; the export finds the conflict, and the attempt is retried instead of
	failing. The cancellation is delivered at the retry point, for a transaction and for a layer."
	#(#transaction #layer) do: [ :way | | log place name script |
		TransactionRegionZeroFailure reset.
		TransactionRegionZeroFailure shared setNote: 'first' reference: nil.
		log := self newLog.
		place := self newCheckpoint.
		name := self newCheckpoint asString.
		script := ScheduleScript named: #retriedExport.
		script checkpoint: #atomicAbortIntercepted for: name occurrence: 1.
		script checkpoint: #noteCommitted.
		script order: #noteCommitted before: #atomicAbortIntercepted.
		[ self runSchedule: script during: [ | task |
			task := self start: [ | body |
				Processor activeProcess name: name.
				body := [ | shared |
					shared := TransactionRegionZeroFailure shared.
					shared note = 'first' ifTrue: [
						[ CleanupCancellationTest spinAt: place ]
							ensure: [ shared signal: 'about ' , shared note ] ].
					log at: 3 put: #published ].
				Transaction atomic: (way == #layer
					ifTrue: [ [ Transaction atomicNested: body ] ]
					ifFalse: [ body ]) ].
			Checkpoint await: place.
			task cancel.
			Checkpoint await: #atomicAbortIntercepted.
			Transaction atomic: [ TransactionRegionZeroFailure shared setNote: 'second' reference: nil ].
			Checkpoint reach: #noteCommitted.
			self assert: task observation awaitOutcome isCancelled description: way ] ]
				ensure: [ TransactionRegionZeroFailure reset ].
		self assert: (log at: 3) isNil ]
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testARetryAfterACodeChangeDeliversTheCancellationAFailureReplaced [
	"The same where code changes before the export, which then retries the attempt (ADR-019 B.10)."
	#(#transaction #layer) do: [ :way | | cell log place name script |
		cell := SharedStorage size: 1 initial: nil.
		log := self newLog.
		place := self newCheckpoint.
		name := self newCheckpoint asString.
		script := ScheduleScript named: #retriedExportAfterACodeChange.
		script checkpoint: #atomicAbortIntercepted for: name occurrence: 1.
		script checkpoint: #codeChanged.
		script order: #codeChanged before: #atomicAbortIntercepted.
		TransactionCodeChangeFixture install: #answerOld.
		[ self runSchedule: script during: [ | task |
			task := self start: [ | body |
				Processor activeProcess name: name.
				body := [
					(cell at: 1) isNil ifTrue: [
						[ CleanupCancellationTest spinAt: place ] ensure: [ Error signal ] ].
					log at: 3 put: #published ].
				way == #layer
					ifTrue: [ Transaction atomic: [
						[ Transaction atomicNested: body ] on: Error do: [ :e | e return: nil ] ] ]
					ifFalse: [ [ Transaction atomic: body ] on: Error do: [ :e | e return: nil ] ] ].
			Checkpoint await: place.
			task cancel.
			Checkpoint await: #atomicAbortIntercepted.
			cell at: 1 put: #changed.
			TransactionCodeChangeFixture install: #answerNew.
			Checkpoint reach: #codeChanged.
			self assert: task observation awaitOutcome isCancelled description: way ] ]
				ensure: [ TransactionCodeChangeFixture restore ].
		self assert: (log at: 3) isNil ]
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testAnotherLayersFailureInACleanupIsTheCleanupsOwn [
	"§8.9: a layer that a cleanup of the transfer runs has no cancellation of the task among its
	sources. Its failure reaches the handler in the cleanup, and the failure that was leaving the
	transaction goes on."
	| log place task |
	log := self newLog.
	place := self newCheckpoint.
	task := self start: [
		[ Transaction atomic: [
			[ Transaction atomicNested: [
				[ CleanupCancellationTest spinAt: place ] ensure: [ Error signal: 'the first layer' ] ] ]
				ensure: [ CleanupCancellationTest failAndHandleAnotherLayer ] ] ]
				on: Error do: [ :e | CleanupCancellationTest note: 5 in: log. e return: nil ].
		CleanupCancellationTest note: 4 in: log ].
	self assert: 'the first layer' equals: (self failureOf: task cancelledAt: place) messageText.
	self assert: 0 equals: (log at: 2)
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testAFailureInACleanupTheLayersFailureRuns [
	"A cleanup that the layer's failure runs fails itself: that error takes its place, with the layer
	and without one, and aborts the transaction; the task ends with it."
	#(#layer #transaction) do: [ :way | | log place task |
		log := self newLog.
		place := self newCheckpoint.
		task := self start: [
			[ Transaction atomic: [ | body |
				body := [ [ CleanupCancellationTest spinAt: place ] ensure: [ Error signal ] ].
				log at: 3 put: #published.
				(way == #layer ifTrue: [ [ Transaction atomicNested: body ] ] ifFalse: [ body ])
					ensure: [ 1 / 0 ] ] ]
				on: Error do: [ :e | CleanupCancellationTest note: 5 in: log. e return: nil ].
			CleanupCancellationTest note: 4 in: log ].
		self assert: #ZeroDivide equals: (self failureOf: task cancelledAt: place) className.
		self assert: 0 equals: (log at: 2).
		self assert: (log at: 3) isNil ]
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testAFailureLeavesALayerInALayer [
	"The failure that took the cancellation's place crosses the boundary of the layer, of the layer
	around it and of the transaction, reconstructed at each: the handler that failALayerAt: sets
	around the inner one is asked no more than the others. A collection on the way finds no trace of
	a discarded layer's chunks."
	| log place task |
	log := self newLog.
	place := self newCheckpoint.
	task := self start: [
		[ Transaction atomic: [
			log at: 3 put: #published.
			[ Transaction atomicNested: [
				[ CleanupCancellationTest failALayerAt: place ]
					ensure: [ RuntimeDiagnostics collectGarbage ] ] ]
				ensure: [ RuntimeDiagnostics collectGarbage ] ] ]
				on: Error do: [ :e | CleanupCancellationTest note: 5 in: log. e return: nil ].
		CleanupCancellationTest note: 4 in: log ].
	self assert: #Error equals: (self failureOf: task cancelledAt: place) className.
	self assert: 0 equals: (log at: 2).
	self assert: (log at: 3) isNil
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testATransactionOfTheCleanupRetries [
	"The cancellation is accepted outside, its cleanup runs the transaction. A layer's failure and a
	conflict there are the cleanup's own: the next attempt runs to its commit, and the cleanup goes
	on. Its error then fails the scope, which no handler outside is asked for (§8.9)."
	| cell log handled task |
	cell := SharedStorage size: 1 initial: 0.
	log := self newLog.
	handled := self newCheckpoint.
	task := self start: [
		CleanupCancellationTest startIn: log.
		[ TaskScope run: [ :scope |
			[ CleanupCancellationTest cancelIn: log ] ensure: [
				Transaction atomic: [
					CleanupCancellationTest failAndHandleAnotherLayer.
					(cell at: 1) = 0 ifTrue: [
						CleanupCancellationTest awaitAConflictOn: cell at: handled ].
					log at: 3 put: #published ].
				CleanupCancellationTest note: 2 in: log.
				Error signal ] ] ]
			on: ScopeFailure do: [ :e | CleanupCancellationTest note: 5 in: log. e return: nil ].
		CleanupCancellationTest note: 4 in: log ].
	log at: 1 put: task cancellation.
	Checkpoint await: handled.
	cell at: 1 put: 1.
	self assert: #ScopeFailure equals: (self failureIn: task observation awaitOutcome) className.
	self assert: 12 equals: (log at: 2).
	self assert: #published equals: (log at: 3)
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testCleanupsInsideACancellationsCleanup [
	"The error first runs what the cleanup established itself, ensure: and ifCurtailed:, each once;
	then it leaves the cleanup."
	| log task |
	log := self newLog.
	task := self start: [
		CleanupCancellationTest startIn: log.
		[ [ CleanupCancellationTest cancelIn: log ] ensure: [
			CleanupCancellationTest note: 2 in: log.
			[ [ Error signal: 'inside' ] ensure: [ CleanupCancellationTest note: 8 in: log ] ]
				ifCurtailed: [ CleanupCancellationTest note: 9 in: log ].
			CleanupCancellationTest note: 3 in: log ] ]
				on: Error do: [ :e | CleanupCancellationTest note: 5 in: log. e return: nil ].
		CleanupCancellationTest note: 4 in: log ].
	self assert: 'inside' equals: (self failureOf: task in: log) messageText.
	self assert: 1289 equals: (log at: 2)
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testAReturnInsideACancellationsCleanupKeepsTheFailure [
	"§8.3, §8.5: the error has escaped the cleanup when the return is executed. The return ends the
	cleanup that the error runs, and the execution ends as a failure."
	| log task |
	log := self newLog.
	task := self start: [
		CleanupCancellationTest startIn: log.
		CleanupCancellationTest failAndReturnInACancellationsCleanupIn: log.
		CleanupCancellationTest note: 5 in: log ].
	self assert: 'inside' equals: (self failureOf: task in: log) messageText.
	self assert: 128 equals: (log at: 2)
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testAnErrorThatLeavesTheCleanupEndsItsHandlers [
	"§8.3, §8.5: the first error has escaped the cleanup when the cleanup it runs signals another. The
	handler around the two, which the cancellation's cleanup had established, has ended: it is not asked,
	neither for a Notification, which has its default action, nor for the second error, which takes the
	first one's place. One that the inner cleanup establishes is asked."
	| log task |
	log := self newLog.
	task := self start: [
		CleanupCancellationTest startIn: log.
		[ CleanupCancellationTest cancelIn: log ] ensure: [
			CleanupCancellationTest note: 2 in: log.
			[ [ Error signal: 'the first' ] ensure: [
				[ 1 / 0 ] on: ZeroDivide do: [ :e | CleanupCancellationTest note: 7 in: log. e return: nil ].
				Notification signal.
				CleanupCancellationTest note: 8 in: log.
				1 / 0 ] ]
				on: ZeroDivide , Notification
				do: [ :e | CleanupCancellationTest note: 5 in: log. e return: nil ].
			CleanupCancellationTest note: 3 in: log ].
		CleanupCancellationTest note: 4 in: log ].
	self assert: #ZeroDivide equals: (self failureOf: task in: log) className.
	self assert: 1278 equals: (log at: 2)
]

{ #category : #fixture }
CleanupCancellationTest class >> failSignalling: aSymbol in: aLog [
	"The body of a cancellation's cleanup. An error leaves it from inside a handler that it has
	established, and the cleanup that the error runs signals what aSymbol says."
	[ [ ZeroDivide signal ] ensure: [
		(#(#notification #resumed) includes: aSymbol) ifTrue: [ Notification signal ].
		aSymbol == #handledInside ifTrue: [
			[ Notification signal ]
				on: Notification
				do: [ :n | self note: 7 in: aLog. n return: 0 ] ].
		aSymbol == #error ifTrue: [ Error signal: 'the second' ].
		self note: 8 in: aLog ] ]
		on: Notification
		do: [ :n |
			self note: 5 in: aLog.
			aSymbol == #resumed ifTrue: [ n resume: 0 ].
			n return: 0 ].
	self note: 3 in: aLog
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testAnErrorThatLeavesTheCleanupIsTheOutcome [
	"§8.5: the task ends as failed, whatever the cleanup that the error runs signals: nothing, a
	Notification that the ended handler would have completed or resumed, one that a handler of that
	cleanup completes, or another error, which is then the outcome."
	#(#(#nothing 8) #(#notification 8) #(#resumed 8) #(#handledInside 78) #(#error 0)) do: [ :row |
		| kind log place task failure |
		kind := row first.
		log := self newLog.
		place := self newCheckpoint.
		task := self start: [
			[ CleanupCancellationTest spinAt: place ]
				ensure: [ CleanupCancellationTest failSignalling: kind in: log ].
			CleanupCancellationTest note: 4 in: log ].
		failure := self failureOf: task cancelledAt: place.
		self
			assert: (kind == #error ifTrue: [ #Error ] ifFalse: [ #ZeroDivide ])
			equals: failure className.
		self assert: row last equals: (log at: 2) ]
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testACancelledJoinInAnErrorsCleanupKeepsTheError [
	"§8.4, §8.5: an error has escaped the cleanup of the transfer, and a cleanup that it runs joins the
	cancelled scope once more. The join ends that cleanup, the innermost, and what goes on is the
	transfer with the error in the cancelled outcome's place."
	| log task name outcome |
	log := self newLog.
	name := self newCheckpoint asString.
	task := self start: [
		Processor activeProcess name: name.
		TaskScope run: [ :scope |
			scope fork: [ [ true ] whileTrue: [ Processor yield ] ].
			[ [ CleanupCancellationTest note: 1 in: log. scope join ] ensure: [
				CleanupCancellationTest note: 2 in: log.
				[ Error signal: 'inside' ] ensure: [
					CleanupCancellationTest note: 8 in: log.
					scope join.
					CleanupCancellationTest note: 6 in: log ].
				CleanupCancellationTest note: 3 in: log ] ]
				ensure: [ CleanupCancellationTest note: 9 in: log ] ].
		CleanupCancellationTest note: 4 in: log ].
	[ RuntimeDiagnostics processes anySatisfy: [ :row |
		(row at: 2) = name and: [ (row at: 5) == #scope ] ] ] whileFalse: [ Processor yield ].
	task cancel.
	outcome := task observation awaitOutcome.
	self assert: 'inside' equals: (self failureIn: outcome) causes first messageText.
	self assert: 1289 equals: (log at: 2)
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testTheBlockOfIfCurtailedAsACancellationsCleanup [
	"ifCurtailed: runs its block for the cancellation as ensure: does, under the same rule."
	| log task |
	log := self newLog.
	task := self start: [
		CleanupCancellationTest startIn: log.
		[ [ CleanupCancellationTest cancelIn: log ] ifCurtailed: [
			CleanupCancellationTest note: 2 in: log.
			Error signal: 'curtailed' ] ]
				on: Error do: [ :e | CleanupCancellationTest note: 5 in: log. e return: nil ].
		CleanupCancellationTest note: 4 in: log ].
	self assert: 'curtailed' equals: (self failureOf: task in: log) messageText.
	self assert: 12 equals: (log at: 2)
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testAHandlerInsideACancellationsCleanup [
	"§8.3: cleanup may establish handlers for its own exceptions; they end nothing but their on:do:.
	Records unchanged behaviour."
	#(#return #end #retryUsing) do: [ :way | | log task |
		log := self newLog.
		task := self start: [
			CleanupCancellationTest startIn: log.
			[ CleanupCancellationTest cancelIn: log ] ensure: [
				CleanupCancellationTest note: 2 in: log.
				log at: 3 put: ([ Error signal. 6 ] on: Error do: [ :e |
					CleanupCancellationTest note: 5 in: log.
					CleanupCancellationTest leave: e by: way ]).
				CleanupCancellationTest note: 3 in: log ].
			CleanupCancellationTest note: 4 in: log ].
		self assert: (self outcomeOf: task in: log) isCancelled description: way.
		self assert: 1253 equals: (log at: 2).
		self assert: 7 equals: (log at: 3) ]
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testAnUnhandledErrorInACancellationsCleanup [
	"§8.5: failure, not a successful cancellation. No handler is there to be asked; that the failure
	retains the cancellation is new."
	| log task |
	log := self newLog.
	task := self start: [
		CleanupCancellationTest startIn: log.
		[ CleanupCancellationTest cancelIn: log ] ensure: [
			CleanupCancellationTest note: 2 in: log.
			Error signal: 'from the cleanup'.
			CleanupCancellationTest note: 3 in: log ].
		CleanupCancellationTest note: 4 in: log ].
	self assert: 'from the cleanup' equals: (self failureOf: task in: log) messageText.
	self assert: 12 equals: (log at: 2)
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testAScopesFailureReplacesTheCancellationItsBodyAccepted [
	"§8.9: an exception escaping the cleanup is a reportable failure of the scope, which takes
	precedence over the cancellation and retains it. The owner accepted the cancellation, so its
	handler for the scope's failure is not asked, and it ends as that failure."
	| log task failure |
	log := self newLog.
	task := self start: [
		CleanupCancellationTest startIn: log.
		[ TaskScope run: [ :scope |
			[ CleanupCancellationTest cancelIn: log ] ensure: [
				CleanupCancellationTest note: 2 in: log.
				Error signal: 'from the cleanup' ] ] ]
				on: ScopeFailure do: [ :e | CleanupCancellationTest note: 5 in: log. e return: nil ].
		CleanupCancellationTest note: 4 in: log ].
	failure := self failureOf: task in: log.
	self assert: #ScopeFailure equals: failure className.
	self assert: 'from the cleanup' equals: failure causes first messageText.
	self assert: 12 equals: (log at: 2)
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testAScopeEstablishesNoFailureFromANotificationOfItsCancelledBody [
	"§8.9: a notification whose default action has run is no reportable failure, so the scope's
	outcome is the cancellation, and its unfinished child is cancelled."
	| log task |
	log := self newLog.
	task := self start: [
		CleanupCancellationTest startIn: log.
		[ TaskScope run: [ :scope |
			scope fork: [ [ true ] whileTrue: [ Processor yield ] ].
			[ CleanupCancellationTest cancelIn: log ] ensure: [
				CleanupCancellationTest note: 2 in: log.
				Notification new signal.
				CleanupCancellationTest note: 3 in: log ] ] ]
				on: Notification do: [ :e | CleanupCancellationTest note: 5 in: log. e return: nil ].
		CleanupCancellationTest note: 4 in: log ].
	self assert: (self outcomeOf: task in: log) isCancelled.
	self assert: 123 equals: (log at: 2)
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testAScopeEstablishesNoFailureFromAReturnOfItsCancelledBody [
	"§8.9: nor is a ^ out of the cleanup through the scope one."
	| log task |
	log := self newLog.
	task := self start: [
		CleanupCancellationTest startIn: log.
		log at: 3 put: (CleanupCancellationTest returnThroughAScopeIn: log).
		CleanupCancellationTest note: 4 in: log ].
	self assert: (self outcomeOf: task in: log) isCancelled.
	self assert: 12 equals: (log at: 2).
	self assert: (log at: 3) isNil
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testAScopeOfTheCleanupFails [
	"§8.9: a scope that the cleanup starts has no cancellation of the task among its sources. Its
	failure retains none and goes to the handler the cleanup established; without one it leaves the
	cleanup as every error of it does."
	#(#inside #outside) do: [ :way | | log task |
		log := self newLog.
		task := self start: [
			CleanupCancellationTest startIn: log.
			[ [ CleanupCancellationTest cancelIn: log ] ensure: [
				way == #outside ifTrue: [ CleanupCancellationTest failAScopeIn: log ].
				[ CleanupCancellationTest failAScopeIn: log ] on: ScopeFailure do: [ :e |
					CleanupCancellationTest note: 5 in: log.
					log at: 3 put: e cancellation isNil.
					e return: nil ].
				CleanupCancellationTest note: 3 in: log ] ]
				on: ScopeFailure do: [ :e | CleanupCancellationTest note: 7 in: log. e return: nil ].
			CleanupCancellationTest note: 4 in: log ].
		way == #outside
			ifTrue: [
				self assert: #ScopeFailure equals: (self failureOf: task in: log) className.
				self assert: 18 equals: (log at: 2) ]
			ifFalse: [
				self assert: (self outcomeOf: task in: log) isCancelled.
				self assert: 1853 equals: (log at: 2).
				self assert: (log at: 3) ] ]
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testATransactionOfTheCleanupCommitsWhatLeavesIt [
	"ADR-019 B.5: a non-local return out of a transaction commits it; the return then ends at the
	cleanup that ran the transaction."
	| log task |
	log := self newLog.
	task := self start: [
		CleanupCancellationTest startIn: log.
		CleanupCancellationTest returnThroughATransactionIn: log.
		CleanupCancellationTest note: 4 in: log ].
	self assert: (self outcomeOf: task in: log) isCancelled.
	self assert: 12 equals: (log at: 2).
	self assert: #published equals: (log at: 3)
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testAHandlerInACancelledTransaction [
	"§8.7: the cancellation discards what the transaction did. The handler inside it, outside the
	cleanup, has ended with the others, and the failure crosses the boundary (§18.4)."
	| log task place |
	log := self newLog.
	place := self newCheckpoint.
	task := self start: [
		Transaction atomic: [
			log at: 3 put: #published.
			[ [ CleanupCancellationTest spinAt: place ] ensure: [ Error signal: 'inside' ] ]
				on: Error do: [ :e | e return: nil ] ].
		CleanupCancellationTest note: 4 in: log ].
	self assert: 'inside' equals: (self failureOf: task cancelledAt: place) messageText.
	self assert: 0 equals: (log at: 2).
	self assert: (log at: 3) isNil
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testANonLocalReturnOutOfACancelledTransaction [
	<conforms: 'F-34.3-673'>
	"§8.3, §8.5, §8.7: the return does not commit the transaction it would leave."
	| log task place |
	log := self newLog.
	place := self newCheckpoint.
	task := self start: [
		CleanupCancellationTest returnOutOfATransactionCancelledAt: place in: log.
		CleanupCancellationTest note: 4 in: log ].
	self assert: (self outcomeOf: task cancelledAt: place) isCancelled.
	self assert: 0 equals: (log at: 2).
	self assert: (log at: 3) isNil
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testAHandlerInACancelledLayer [
	"The same inside an atomicNested: layer: the layer and the transaction are discarded."
	| log task place |
	log := self newLog.
	place := self newCheckpoint.
	task := self start: [
		Transaction atomic: [
			log at: 3 put: #published.
			Transaction atomicNested: [
				[ [ CleanupCancellationTest spinAt: place ] ensure: [ Error signal: 'inside' ] ]
					on: Error do: [ :e | e return: nil ] ] ].
		CleanupCancellationTest note: 4 in: log ].
	self assert: 'inside' equals: (self failureOf: task cancelledAt: place) messageText.
	self assert: 0 equals: (log at: 2).
	self assert: (log at: 3) isNil
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testATransactionsFailureReplacesTheCancellation [
	"§8.7: an exception escaping the cancellation's cleanup follows the failure-export protocol. The
	transaction is discarded and fails; the task was cancelled, so it ends with that failure, and
	its handler is not asked."
	| log task place |
	log := self newLog.
	place := self newCheckpoint.
	task := self start: [
		[ Transaction atomic: [
			log at: 3 put: #published.
			[ CleanupCancellationTest spinAt: place ] ensure: [ Error signal: 'inside' ] ] ]
				on: Error do: [ :e | CleanupCancellationTest note: 5 in: log. e return: nil ].
		CleanupCancellationTest note: 4 in: log ].
	self assert: 'inside' equals: (self failureOf: task cancelledAt: place) messageText.
	self assert: 0 equals: (log at: 2).
	self assert: (log at: 3) isNil
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testALayersFailureReplacesTheCancellation [
	"The same at a layer's boundary: the layer is discarded, and the transaction, whose handler is not
	asked for its failure, with it."
	| log task place |
	log := self newLog.
	place := self newCheckpoint.
	task := self start: [
		Transaction atomic: [
			log at: 3 put: #published.
			CleanupCancellationTest failALayerAt: place ].
		CleanupCancellationTest note: 4 in: log ].
	self assert: #Error equals: (self failureOf: task cancelledAt: place) className.
	self assert: 0 equals: (log at: 2).
	self assert: (log at: 3) isNil
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testAFuturesCancellationAsksNoHandler [
	"A future, whose process is cancelled because its pending endpoint is abandoned (§4.20.2). Nobody
	holds an observation of it, so an outer cleanup says when it ends."
	| log place receiver |
	log := self newLog.
	place := self newCheckpoint.
	receiver := TransferReceiver new.
	[ [ [ [ CleanupCancellationTest note: 1 in: log. CleanupCancellationTest spinAt: place ]
		ensure: [
			CleanupCancellationTest note: 2 in: log.
			Error signal ] ]
				on: Error do: [ :e | CleanupCancellationTest note: 5 in: log. e return: nil ].
		CleanupCancellationTest note: 4 in: log ]
			ensure: [ log at: 3 put: #ended ] ] futureTransferTo: receiver.
	Checkpoint await: place.
	receiver abandon.
	[ (log at: 3) isNil ] whileTrue: [ Processor yield ].
	self assert: 12 equals: (log at: 2)
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testAForksCancellationAsksNoHandler [
	"A structured child, cancelled through its scope's word (ADR-018 E.4), ends as a failure; so does
	the owner, whose join accepted the cancellation (§8.9)."
	| log task failure |
	log := self newLog.
	task := self start: [
		CleanupCancellationTest startIn: log.
		TaskScope run: [ :scope |
			scope fork: [
				[ [ CleanupCancellationTest cancelTheOwnerIn: log ] ensure: [
					CleanupCancellationTest note: 2 in: log.
					Error signal: 'the fork' ] ]
						on: Error do: [ :e | CleanupCancellationTest note: 5 in: log. e return: nil ].
				CleanupCancellationTest note: 6 in: log ].
			scope join ].
		CleanupCancellationTest note: 4 in: log ].
	failure := self failureOf: task in: log.
	self assert: 'the fork' equals: failure causes first messageText.
	self assert: failure causes first retainsCancellation.
	self assert: 12 equals: (log at: 2)
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testACancellationAJoinDeliversAsksNoHandler [
	"The join accepts the owner's request, waits for the child and delivers the cancellation itself
	(§10.7): the same transfer. The test makes the request once the owner waits in the join."
	| log task name |
	log := self newLog.
	name := self newCheckpoint asString.
	task := self start: [
		Processor activeProcess name: name.
		TaskScope run: [ :scope |
			scope fork: [ [ true ] whileTrue: [ Processor yield ] ].
			[ [ CleanupCancellationTest note: 1 in: log. scope join ] ensure: [
				CleanupCancellationTest note: 2 in: log.
				Error signal: 'after the join' ] ]
					on: Error do: [ :e | CleanupCancellationTest note: 5 in: log. e return: nil ].
			CleanupCancellationTest note: 6 in: log ].
		CleanupCancellationTest note: 4 in: log ].
	[ RuntimeDiagnostics processes anySatisfy: [ :row |
		(row at: 2) = name and: [ (row at: 5) == #scope ] ] ] whileFalse: [ Processor yield ].
	task cancel.
	self
		assert: 'after the join'
		equals: (self failureIn: task observation awaitOutcome) causes first messageText.
	self assert: 12 equals: (log at: 2)
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testAJoinOfACancelledScopeEndsItsCleanup [
	<conforms: 'F-34.3-681'>
	"§8.4: the scope has recorded Cancelled when a cleanup of the transfer joins it once more. The
	join delivers that outcome as elsewhere: the cleanup ends there, the one nested around the join
	runs, and the transfer under way goes on with the cleanups that remain — with the failure in the
	cancelled outcome's place, where there is one. The half of the row on a normal exit needs a
	cancellation capability for a child (§8.11.4), which the corpus does not provide."
	#(#cancelled #failed) do: [ :way | | log task name outcome |
		log := self newLog.
		name := self newCheckpoint asString.
		task := self start: [
			Processor activeProcess name: name.
			TaskScope run: [ :scope |
				scope fork: [ [ true ] whileTrue: [ Processor yield ] ].
				[ [ [ CleanupCancellationTest note: 1 in: log. scope join ]
					ensure: [ way == #failed ifTrue: [ Error signal: 'before the second join' ] ] ]
					ensure: [
						CleanupCancellationTest note: 2 in: log.
						[ scope join. CleanupCancellationTest note: 6 in: log ]
							ensure: [ CleanupCancellationTest note: 8 in: log ].
						CleanupCancellationTest note: 6 in: log ] ]
					ensure: [ CleanupCancellationTest note: 9 in: log ] ].
			CleanupCancellationTest note: 4 in: log ].
		[ RuntimeDiagnostics processes anySatisfy: [ :row |
			(row at: 2) = name and: [ (row at: 5) == #scope ] ] ] whileFalse: [ Processor yield ].
		task cancel.
		outcome := task observation awaitOutcome.
		way == #failed
			ifTrue: [ self
				assert: 'before the second join'
				equals: (self failureIn: outcome) causes first messageText ]
			ifFalse: [ self assert: outcome isCancelled ].
		self assert: 1289 equals: (log at: 2) ]
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testACallbacksCancellationAsksNoHandler [
	"The callback of a parallel collection, whose failure the invoker ends with."
	| log task failure |
	log := self newLog.
	task := self start: [
		CleanupCancellationTest startIn: log.
		#(1) parallelCollect: [ :each |
				[ [ CleanupCancellationTest cancelTheOwnerIn: log ] ensure: [
					CleanupCancellationTest note: 2 in: log.
					Error signal: 'the callback' ] ]
						on: Error do: [ :e | CleanupCancellationTest note: 5 in: log. e return: nil ].
				CleanupCancellationTest note: 6 in: log ].
		CleanupCancellationTest note: 4 in: log ].
	failure := self failureOf: task in: log.
	self assert: #CollectionFailure equals: failure className.
	self assert: 'the callback' equals: failure causes first messageText.
	self assert: 12 equals: (log at: 2)
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testACallbacksCancellationAsksNoHandlerInATransaction [
	"A closed child of the transaction's family (ADR-020 F.1): its failure fails the operation, and
	the transaction with it, so nothing is committed."
	| log task place |
	log := self newLog.
	place := self newCheckpoint.
	task := self start: [
		Transaction atomic: [
			log at: 3 put: #published.
			[ #(1) parallelCollect: [ :each |
				[ [ CleanupCancellationTest spinAt: place ] ensure: [ Error signal ] ]
					on: Error do: [ :e | e return: nil ] ] ]
						on: CollectionFailure do: [ :e | e return: nil ] ].
		CleanupCancellationTest note: 4 in: log ].
	self failureOf: task cancelledAt: place.
	self assert: 0 equals: (log at: 2).
	self assert: (log at: 3) isNil
]

{ #category : #fixture }
CleanupCancellationTest class >> lendingIn: anExchange [
	"A transaction that lends an array and a PrimitiveValueFixture of a shared region, handed over in
	anExchange, to one member until the cleanup of another process waits for the fixture."
	| region whole |
	region := SharedRegion create.
	anExchange at: 1 put: (region allocateDuring: [ Array with: 0 ]).
	anExchange at: 2 put: (region allocateDuring: [ PrimitiveValueFixture new ]).
	whole := region registerSubregionContaining: { anExchange at: 1. anExchange at: 2 }.
	Transaction atomic: [
		#(1)
			parallelDo: [ :i |
				Checkpoint reach: #lent.
				SequentialRegrantTest awaitNote: #cleanupWaits ]
			under: (BorrowRequest exclusiveEach: { whole }) ].
	^ #returned
]

{ #category : #fixture }
CleanupCancellationTest class >> waitFor: aSymbol in: anExchange [
	"In the process 'waiter': wait for what the transaction has lent, in a primitive or in a bytecode
	that reads an instance variable, and once more in a cleanup that is no block."
	Processor activeProcess name: 'waiter'.
	SequentialRegrantTest awaitNote: #lent.
	[ aSymbol == #primitive
		ifTrue: [ (anExchange at: 1) at: 1 put: 1 ]
		ifFalse: [ (anExchange at: 2) held ] ]
		ensure: (anExchange at: 2)
]

{ #category : #fixture }
CleanupCancellationTest >> waitAgainInACleanupAfter: aSymbol [
	"A process is cancelled while it waits for a transaction's grant. Its cleanup is no block and waits
	for the same grant, in the step that delivers the cancellation: the process parks once more. The
	grant's return wakes it, or nothing would any more, for a cancellation does not reach a cleanup."
	| exchange lender waiter row steps |
	exchange := SharedStorage size: 2 initial: nil.
	row := [ RuntimeDiagnostics processes detect: [ :each | (each at: 2) = 'waiter' ] ].
	lender := self start: [ CleanupCancellationTest lendingIn: exchange ].
	waiter := self start: [ CleanupCancellationTest waitFor: aSymbol in: exchange ].
	SequentialRegrantTest waitUntil: [ SequentialRegrantTest isWaiting: 'waiter' ].
	steps := row value at: 6.
	waiter cancel.
	SequentialRegrantTest waitUntil: [
		(SequentialRegrantTest isWaiting: 'waiter') and: [ (row value at: 6) > steps ] ].
	Checkpoint reach: #cleanupWaits.
	self assert: #returned equals: lender value.
	self assert: waiter awaitOutcome isCancelled
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testACleanupThatWaitsForTheGrantAPrimitiveWaitedFor [
	"§4.16.6, §8.3; ADR-020 I.5: what the cancelled wait had registered goes before the cleanup
	begins, and what the cleanup's wait registers stays. The wait is a primitive's."
	self waitAgainInACleanupAfter: #primitive
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testACleanupThatWaitsForTheGrantABytecodeWaitedFor [
	"As above; the cancelled wait is that of an instance variable's read, whose bytecode is executed
	again."
	self waitAgainInACleanupAfter: #bytecode
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testAnActorsTurnsCancellationAsksNoHandler [
	"§15.6: the turn ends as a failure, the actor serves its next message."
	| log control request |
	log := self newLog.
	control := Actor spawn: CleanupCancellationActor.
	request := control reference request: #handleIn: with: log.
	log at: 1 put: request cancellation.
	self assert: 'the turn' equals: (self failureIn: request awaitOutcome) messageText.
	self assert: 12 equals: (log at: 2).
	self assert: #next equals: (control reference request: #next) value.
	control close
]

{ #category : #fixture }
CleanupCancellationTest >> cancelledProducer [
	"The observation of an independent task that has ended as cancelled."
	| producer |
	producer := Task execute: [ [ true ] whileTrue: [ Processor yield ] ].
	producer cancel.
	self assert: producer observation awaitOutcome isCancelled.
	^ producer observation
]

{ #category : #tests }
CleanupCancellationTest >> testACancelledProducersValueInTheCleanup [
	<conforms: 'F-34.3-551'>
	"§34.3 'the same observation' — value on a cancelled producer — 'inside a cleanup block, with a
	request against the observer recorded while the block runs: value signaling the
	cancelled-producer condition, a handler inside the cleanup block handling it, the rest of the
	block running, and the request delivered at the first cancellation point after the block'
	(§8.4, §8.8, §9.3)."
	| log producer task |
	log := self newLog.
	producer := self cancelledProducer.
	task := self start: [
		CleanupCancellationTest startIn: log.
		[ CleanupCancellationTest note: 1 in: log ] ensure: [
			CleanupCancellationTest note: 2 in: log.
			(log at: 1) cancel.
			log at: 3 put: ([ producer value ] on: ProducerCancelled do: [ :e |
				CleanupCancellationTest note: 5 in: log.
				e return: #handled ]).
			CleanupCancellationTest note: 3 in: log ].
		CleanupCancellationTest note: 4 in: log ].
	self assert: (self outcomeOf: task in: log) isCancelled.
	self assert: #handled equals: (log at: 3).
	self assert: 1253 equals: (log at: 2)
]

{ #category : #tests }
CleanupCancellationTest >> testACancelledProducersValueFailsACancellationsCleanup [
	<conforms: 'F-34.3-552'>
	"§34.3 'an observer whose cancellation is under way and whose cleanup block observes a cancelled
	producer with value and handles nothing: the rest of that cleanup block not running, the outer
	cleanup blocks running once each, and the observer ending as a failure and not as cancelled'
	(§8.3, §8.5, §8.8). The handler outside the cleanup is not asked; the failure is the
	condition's, and it retains the cancellation (§8.9)."
	| log producer task |
	log := self newLog.
	producer := self cancelledProducer.
	task := self start: [
		CleanupCancellationTest startIn: log.
		[ [ [ [ CleanupCancellationTest cancelIn: log ] ensure: [
				CleanupCancellationTest note: 2 in: log.
				producer value.
				CleanupCancellationTest note: 3 in: log ] ]
			ensure: [ CleanupCancellationTest note: 7 in: log ] ]
			ensure: [ CleanupCancellationTest note: 8 in: log ] ]
			on: Error do: [ :e | CleanupCancellationTest note: 5 in: log ].
		CleanupCancellationTest note: 4 in: log ].
	self assert: #ProducerCancelled equals: (self failureOf: task in: log) className.
	self assert: 1278 equals: (log at: 2)
]

{ #category : #tests }
CleanupCancellationTest >> testACancelledProducersOutcomeInTheCleanup [
	<conforms: 'F-34.3-553'>
	"§34.3 'awaitOutcome on a cancelled producer inside a cleanup block returning a Cancelled
	description while a request against the observer is deferred, and the cleanup block completing'
	(§8.4, §8.8 'returns a cancellation description as ordinary data')."
	| log producer task |
	log := self newLog.
	producer := self cancelledProducer.
	task := self start: [
		CleanupCancellationTest startIn: log.
		[ CleanupCancellationTest note: 1 in: log. (log at: 1) cancel ] ensure: [
			| outcome |
			CleanupCancellationTest note: 2 in: log.
			outcome := producer awaitOutcome.
			log at: 3 put: (outcome isCancelled and: [ outcome cancellationDescription notNil ]).
			CleanupCancellationTest note: 3 in: log ].
		CleanupCancellationTest note: 4 in: log ].
	self assert: (self outcomeOf: task in: log) isCancelled.
	self assert: (log at: 3).
	self assert: 123 equals: (log at: 2)
]
