"A cancellation and the cleanup of ensure: (spec §8.3-§8.5; ADR-003's notes of slice WS-EN): once
the protected block has been entered its cleanup runs, once and whole, wherever the request arrives.
The runtime masks the cancellation while a cleanup runs, on both of its paths: the unwinder's, after
an error, a non-local return or a delivered cancellation, and the normal one, where ensure: itself
evaluates the cleanup after its receiver completed. Before the slice the normal path was not masked:
a request that arrived with the receiver's last send skipped the cleanup, and one that arrived in
the cleanup cut it off. ifCurtailed: evaluates nothing once its receiver completed.

Once a cancellation is accepted its cleanups are as far as any other transfer goes (§8.3, §8.5;
ADR-003's notes of slice WS-CX): a handler outside such a cleanup runs for an error of it, and where
the handler returns, retries or is left otherwise the cancellation goes on. A failure a scope or a
transaction establishes from the error replaces the cancellation (§8.7, §8.9).

The place of a request is the same under either executor, whatever the seed, unless a test says
otherwise. Most tasks ask for their own cancellation, through the capability the test hands them in
the first element of a shared log. A transaction requests none: its task says at a checkpoint where
it is and spins there until the test's request is delivered. A few other tasks do the same, or wait
in their join. The log's second element is the trace, a decimal number whose digits are the places
passed: 1 the protected block, 2 the cleanup's begin, 3 its end, 4 the statement after the ensure:,
5 a place a test names, a handler in the tests of an accepted cancellation, 6 a place no test
reaches, 7 to 9 further places a test names. Spawned blocks reach no state of the test case, which
is process-owned.

A test of an accepted cancellation that records unchanged behaviour, as its comment says, passed
before slice WS-CX as well."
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
	"A cleanup between two others: it ends normally, handles an error of its own, or fails with an
	error that a handler outside it handles."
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
	"In a transaction: a layer is cancelled, its cleanup fails, and the transaction handles the
	layer's failure."
	[ Transaction atomicNested: [ [ self spinAt: aCheckpoint ] ensure: [ Error signal ] ] ]
		on: Error do: [ :e | e return: nil ]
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
	"Repeated requests do not interrupt it either (§8.4)."
	| log task |
	log := self newLog.
	task := self start: [
		CleanupCancellationTest startIn: log.
		[ CleanupCancellationTest note: 1 in: log ] ensure: [
			CleanupCancellationTest note: 2 in: log.
			(log at: 1) cancel.
			(log at: 1) cancel.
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
CleanupCancellationTest >> testNoHandlerOutsideTheCleanupEndsTheCancellation [
	"§8.3: a handler established outside the cleanup is found for its error and runs, but it cannot
	suppress the transfer: whether it returns, falls off its end or retries, the cancellation goes
	on, its value dropped and nothing evaluated again."
	#(#return #end #retry #retryUsing) do: [ :way | | log task |
		log := self newLog.
		task := self start: [
			CleanupCancellationTest startIn: log.
			log at: 3 put: ([ [ CleanupCancellationTest cancelIn: log ] ensure: [
				CleanupCancellationTest note: 2 in: log.
				Error signal.
				CleanupCancellationTest note: 3 in: log ] ]
					on: Error do: [ :e |
						CleanupCancellationTest note: 5 in: log.
						CleanupCancellationTest leave: e by: way ]).
			CleanupCancellationTest note: 4 in: log ].
		self assert: (self outcomeOf: task in: log) isCancelled description: way.
		self assert: 125 equals: (log at: 2).
		self assert: (log at: 3) isNil ]
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testAWaitInTheHandlerIsNoCancellationPoint [
	"The handler runs above the cleanup, under its mask: like a cleanup it runs whole, so one that
	never ends cannot be cancelled. Records unchanged behaviour."
	| log task |
	log := self newLog.
	task := self start: [
		CleanupCancellationTest startIn: log.
		[ [ CleanupCancellationTest cancelIn: log ] ensure: [
			CleanupCancellationTest note: 2 in: log.
			Error signal ] ]
				on: Error do: [ :e |
					(log at: 1) cancel.
					log at: 3 put: [ 5 timesRepeat: [ Processor yield ]. 42 ] future value.
					CleanupCancellationTest note: 5 in: log ].
		CleanupCancellationTest note: 4 in: log ].
	self assert: (self outcomeOf: task in: log) isCancelled.
	self assert: 125 equals: (log at: 2).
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
CleanupCancellationTest >> testAResumptionInsideTheCleanup [
	"The handler outside resumes: the transfer stays in the cleanup, which goes on to its end.
	Records unchanged behaviour."
	| log task |
	log := self newLog.
	task := self start: [
		CleanupCancellationTest startIn: log.
		[ [ CleanupCancellationTest cancelIn: log ] ensure: [
			CleanupCancellationTest note: 2 in: log.
			log at: 3 put: Warning new signal.
			CleanupCancellationTest note: 3 in: log ] ]
				on: Warning do: [ :e | CleanupCancellationTest note: 5 in: log. e resume: 7 ].
		CleanupCancellationTest note: 4 in: log ].
	self assert: (self outcomeOf: task in: log) isCancelled.
	self assert: 1253 equals: (log at: 2).
	self assert: 7 equals: (log at: 3)
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testTheCleanupOfAHandlerLeavesWithItsException [
	"The cancellation is accepted in a handler, whose cleanup sends the handler's own exception a
	message that leaves it: a resumption too would leave the cleanup."
	#(#return #retry #retryUsing #resume) do: [ :way | | log task |
		log := self newLog.
		task := self start: [
			CleanupCancellationTest startIn: log.
			[ Warning new signal. CleanupCancellationTest note: 6 in: log ]
				on: Warning do: [ :e |
					CleanupCancellationTest note: 5 in: log.
					[ CleanupCancellationTest cancelIn: log ] ensure: [
						CleanupCancellationTest note: 2 in: log.
						CleanupCancellationTest leave: e by: way ] ].
			CleanupCancellationTest note: 4 in: log ].
		self assert: (self outcomeOf: task in: log) isCancelled description: way.
		self assert: 512 equals: (log at: 2) ]
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testTheHandlerForwards [
	"pass, outer and signal search on from the handler; the transfer of the handler they find leaves
	the cleanup as well."
	#(#pass #outer #signal) do: [ :way | | log task |
		log := self newLog.
		task := self start: [
			CleanupCancellationTest startIn: log.
			[ [ [ CleanupCancellationTest cancelIn: log ] ensure: [
				CleanupCancellationTest note: 2 in: log.
				Error signal.
				CleanupCancellationTest note: 3 in: log ] ]
					on: Error do: [ :e |
						CleanupCancellationTest note: 5 in: log.
						CleanupCancellationTest leave: e by: way.
						CleanupCancellationTest note: 6 in: log ] ]
					on: Error do: [ :e | CleanupCancellationTest note: 7 in: log. e return: nil ].
			CleanupCancellationTest note: 4 in: log ].
		self assert: (self outcomeOf: task in: log) isCancelled description: way.
		self assert: 1257 equals: (log at: 2) ]
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testAnErrorInTheHandlerHandledFurtherOut [
	"The handler's own error leaves the cleanup no more than the cleanup's does."
	| log task |
	log := self newLog.
	task := self start: [
		CleanupCancellationTest startIn: log.
		[ [ [ CleanupCancellationTest cancelIn: log ] ensure: [
			CleanupCancellationTest note: 2 in: log.
			Error signal ] ]
				on: Error do: [ :e | CleanupCancellationTest note: 5 in: log. 1 / 0 ] ]
				on: ZeroDivide do: [ :e | CleanupCancellationTest note: 7 in: log. e return: nil ].
		CleanupCancellationTest note: 4 in: log ].
	self assert: (self outcomeOf: task in: log) isCancelled.
	self assert: 1257 equals: (log at: 2)
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testAnUnhandledErrorInTheHandler [
	"§8.5: an exception that escapes the cleanup unhandled produces failure. Records unchanged
	behaviour."
	| log task |
	log := self newLog.
	task := self start: [
		CleanupCancellationTest startIn: log.
		[ [ CleanupCancellationTest cancelIn: log ] ensure: [
			CleanupCancellationTest note: 2 in: log.
			Error signal ] ]
				on: Error do: [ :e | CleanupCancellationTest note: 5 in: log. 1 / 0 ].
		CleanupCancellationTest note: 4 in: log ].
	self assert: (self outcomeOf: task in: log) isFailed.
	self assert: 125 equals: (log at: 2)
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testEveryCleanupRunsOnceAndTheHandlerForEachError [
	"The cancellation goes on from the inner cleanup to the outer ones, inside the handler and
	outside it; the handler answers each error."
	| log task |
	log := self newLog.
	task := self start: [
		CleanupCancellationTest startIn: log.
		[ [ [ [ CleanupCancellationTest cancelIn: log ] ensure: [
			CleanupCancellationTest note: 2 in: log.
			Error signal.
			CleanupCancellationTest note: 3 in: log ] ] ensure: [
				CleanupCancellationTest note: 8 in: log.
				Error signal.
				CleanupCancellationTest note: 3 in: log ] ]
					on: Error do: [ :e | CleanupCancellationTest note: 5 in: log. e return: nil ] ]
					ensure: [ CleanupCancellationTest note: 9 in: log ].
		CleanupCancellationTest note: 4 in: log ].
	self assert: (self outcomeOf: task in: log) isCancelled.
	self assert: 125859 equals: (log at: 2)
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testAnUnhandledErrorInALaterCleanup [
	"The first cleanup's error is handled, the second's is not: failure (§8.5). Records unchanged
	behaviour."
	| log task |
	log := self newLog.
	task := self start: [
		CleanupCancellationTest startIn: log.
		[ [ [ CleanupCancellationTest cancelIn: log ] ensure: [
			CleanupCancellationTest note: 2 in: log.
			1 / 0 ] ]
				on: ZeroDivide do: [ :e | CleanupCancellationTest note: 5 in: log. e return: nil ] ]
				ensure: [ CleanupCancellationTest note: 8 in: log. Error signal: 'the later cleanup' ].
		CleanupCancellationTest note: 4 in: log ].
	self assert: (self outcomeOf: task in: log) isFailed.
	self assert: 1258 equals: (log at: 2)
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testAFailureOfTheCleanupIsNotEndedByALaterCleanupsError [
	"The first cleanup's error is unhandled and ends the task (§8.5); that a handler outside handles
	an error of the next cleanup does not let the cancelled task go on."
	| log task |
	log := self newLog.
	task := self start: [
		CleanupCancellationTest startIn: log.
		[ [ [ CleanupCancellationTest cancelIn: log ] ensure: [
			CleanupCancellationTest note: 2 in: log.
			Error signal: 'the first cleanup' ] ] ensure: [
				CleanupCancellationTest note: 8 in: log.
				1 / 0 ] ]
				on: ZeroDivide do: [ :e | CleanupCancellationTest note: 5 in: log. e return: nil ].
		CleanupCancellationTest note: 4 in: log ].
	self assert: (self outcomeOf: task in: log) isFailed.
	self assert: 1285 equals: (log at: 2)
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testAFailureOfTheCleanupOutlivesEveryLaterCleanup [
	"The first cleanup's error is unhandled. However the two after it end, an error of the fourth
	that a handler outside handles does not let the cancelled task go on."
	#(#(#end 128895) #(#inside 128895) #(#outside 12858595)) do: [ :way | | log task outcome |
		log := self newLog.
		task := self start: [
			CleanupCancellationTest startIn: log.
			[ [ [ [ [ CleanupCancellationTest cancelIn: log ] ensure: [
				CleanupCancellationTest note: 2 in: log.
				Error signal: 'the first cleanup' ] ]
				ensure: [ CleanupCancellationTest afterACleanup: way first in: log ] ]
				ensure: [ CleanupCancellationTest afterACleanup: way first in: log ] ]
				ensure: [ CleanupCancellationTest note: 9 in: log. 1 / 0 ] ]
					on: ZeroDivide do: [ :e | CleanupCancellationTest note: 5 in: log. e return: nil ].
			CleanupCancellationTest note: 4 in: log ].
		outcome := self outcomeOf: task in: log.
		self assert: outcome isFailed description: way first.
		self assert: 'the first cleanup' equals: outcome failureDescription messageText.
		self assert: way last equals: (log at: 2) ]
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testAFailureOfTheCleanupOutlivesLaterCleanupsInAScope [
	"The same in a scope's body: the failure goes on to the scope's boundary."
	| log task |
	log := self newLog.
	task := self start: [
		CleanupCancellationTest startIn: log.
		[ TaskScope run: [ :scope |
			[ [ [ [ CleanupCancellationTest cancelIn: log ] ensure: [
				CleanupCancellationTest note: 2 in: log.
				Error signal: 'the first cleanup' ] ]
				ensure: [ CleanupCancellationTest note: 8 in: log ] ]
				ensure: [ CleanupCancellationTest note: 9 in: log. 1 / 0 ] ]
					on: ZeroDivide do: [ :e | CleanupCancellationTest note: 5 in: log. e return: nil ].
			CleanupCancellationTest note: 6 in: log ] ]
				on: ScopeFailure do: [ :e |
					CleanupCancellationTest note: 7 in: log.
					e cancellation isNil ifFalse: [ log at: 3 put: e cause messageText ].
					e return: nil ].
		CleanupCancellationTest note: 4 in: log ].
	self assert: (self outcomeOf: task in: log) isSucceeded.
	self assert: 1289574 equals: (log at: 2).
	self assert: 'the first cleanup' equals: (log at: 3)
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testAFailureOfTheCleanupOutlivesLaterCleanupsInATransaction [
	"The same in a transaction and in a layer: the failure goes on to the boundary, whose failure
	the handler outside it handles."
	#(#transaction #layer) do: [ :way | | log place task |
		log := self newLog.
		place := self newCheckpoint.
		task := self start: [ | body |
			body := [
				log at: 3 put: #published.
				[ [ [ [ CleanupCancellationTest spinAt: place ]
					ensure: [ Error signal: 'the first cleanup' ] ]
					ensure: [ log at: 1 ] ]
					ensure: [ 1 / 0 ] ]
						on: ZeroDivide do: [ :e | e return: nil ] ].
			way == #layer
				ifTrue: [ Transaction atomic: [
					[ Transaction atomicNested: body ]
						on: Error do: [ :e | log at: 3 put: e messageText. e return: nil ] ] ]
				ifFalse: [
					[ Transaction atomic: body ]
						on: Error do: [ :e | log at: 3 put: e messageText. e return: nil ] ] ].
		self assert: (self outcomeOf: task cancelledAt: place) isSucceeded description: way.
		self assert: 'the first cleanup' equals: (log at: 3) ]
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testACancellationGoesOnBelowABoundary [
	"A scope, a transaction and a layer whose cleanups end hand the cancellation on: an error of a
	cleanup outside them, handled outside that, does not end it."
	#(#scope #transaction #layer) do: [ :way | | log place task |
		log := self newLog.
		place := self newCheckpoint.
		task := self start: [
			[ [ CleanupCancellationTest spinIn: way at: place failing: false ] ensure: [
				CleanupCancellationTest note: 8 in: log.
				1 / 0 ] ]
					on: ZeroDivide do: [ :e | CleanupCancellationTest note: 5 in: log. e return: nil ].
			CleanupCancellationTest note: 4 in: log ].
		self assert: (self outcomeOf: task cancelledAt: place) isCancelled description: way.
		self assert: 85 equals: (log at: 2) ]
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testAFacilitysFailureIsAnOrdinaryOneBelowItsBoundary [
	"§8.7, §8.9: the failure of a scope, a transaction or a layer has taken the cancellation's
	place, which is not delivered again. Unhandled, it unwinds as an error without a cancellation
	does: a handled error of a cleanup below the boundary ends it. Records unchanged behaviour."
	#(#scope #transaction #layer) do: [ :way | | log place task |
		log := self newLog.
		place := self newCheckpoint.
		task := self start: [
			[ [ CleanupCancellationTest spinIn: way at: place failing: true ] ensure: [
				CleanupCancellationTest note: 8 in: log.
				1 / 0 ] ]
					on: ZeroDivide do: [ :e | CleanupCancellationTest note: 5 in: log. e return: nil ].
			CleanupCancellationTest note: 4 in: log ].
		self assert: (self outcomeOf: task cancelledAt: place) isSucceeded description: way.
		self assert: 854 equals: (log at: 2) ]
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
				on: ScopeFailure do: [ :e |
					log at: 3 put: e cancellation notNil.
					e return: nil ] ].
	self assert: (self outcomeOf: task in: log) isSucceeded.
	self assert: 128 equals: (log at: 2).
	self assert: (log at: 3)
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
	conflict and is retried. In the second a layer's failure takes the cancellation's place and is
	handled; then that attempt meets a conflict too. Its retry point delivers the cancellation: no
	third attempt begins."
	| cell log first place handled task |
	cell := SharedStorage size: 1 initial: 0.
	log := self newLog.
	first := self newCheckpoint.
	place := self newCheckpoint.
	handled := self newCheckpoint.
	task := self start: [
		Transaction atomic: [
			(cell at: 1) = 0 ifTrue: [ CleanupCancellationTest awaitAConflictOn: cell at: first ].
			(cell at: 1) = 1 ifTrue: [
				CleanupCancellationTest failALayerAt: place.
				CleanupCancellationTest awaitAConflictOn: cell at: handled ].
			log at: 3 put: #published ] ].
	Checkpoint await: first.
	cell at: 1 put: 1.
	Checkpoint await: place.
	task cancel.
	Checkpoint await: handled.
	cell at: 1 put: 2.
	self assert: task observation awaitOutcome isCancelled.
	self assert: (log at: 3) isNil
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testARetryDeliversTheReplacedCancellationOnce [
	"The cancellation the retry point delivers ends the transaction; a scope around it whose cleanup
	then fails takes its place (§8.9), and the task goes on: nothing is delivered a second time."
	| cell log place handled task |
	cell := SharedStorage size: 1 initial: 0.
	log := self newLog.
	place := self newCheckpoint.
	handled := self newCheckpoint.
	task := self start: [
		[ TaskScope run: [ :scope |
			[ Transaction atomic: [
				(cell at: 1) = 0 ifTrue: [
					CleanupCancellationTest failALayerAt: place.
					CleanupCancellationTest awaitAConflictOn: cell at: handled ].
				log at: 3 put: #published ] ]
				ensure: [ CleanupCancellationTest note: 2 in: log. Error signal ] ] ]
			on: ScopeFailure do: [ :e |
				e cancellation isNil ifFalse: [ CleanupCancellationTest note: 5 in: log ].
				e return: nil ].
		3 timesRepeat: [ Processor yield ].
		Processor checkCancellation.
		CleanupCancellationTest note: 4 in: log ].
	Checkpoint await: place.
	task cancel.
	Checkpoint await: handled.
	cell at: 1 put: 1.
	self assert: task observation awaitOutcome isSucceeded.
	self assert: 254 equals: (log at: 2).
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
CleanupCancellationTest >> testAnAbortByAnotherErrorDeliversTheReplacedCancellation [
	"ADR-020 E.5: the layer's failure is handled in the transaction, then another error aborts the
	attempt, and with it the acceptance the attempt had noted: the request is delivered after the
	abort, as one that a join of the attempt accepted. The layer's own failure leaving the
	transaction delivers none (testAFacilitysFailureIsAnOrdinaryOneBelowItsBoundary), nor does a
	commit (testALayersFailureReplacesTheCancellation)."
	| log place task |
	log := self newLog.
	place := self newCheckpoint.
	task := self start: [
		[ Transaction atomic: [
			CleanupCancellationTest failALayerAt: place.
			log at: 3 put: #published.
			1 / 0 ] ]
				on: ZeroDivide do: [ :e | e return: nil ].
		CleanupCancellationTest note: 4 in: log ].
	self assert: (self outcomeOf: task cancelledAt: place) isCancelled.
	self assert: 0 equals: (log at: 2).
	self assert: (log at: 3) isNil
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testAnotherLayersFailureLeavesTheReplacedCancellationToItsFailure [
	"The layer's failure leaves the transaction and is handled outside, which ends the matter (§8.9).
	That another layer fails on the way, handled there, changes nothing: in a cleanup the failure
	runs, in a handler that passes it on, or after the layer it was handled in has merged. Records
	unchanged behaviour."
	#(#cleanup #handler #merged) do: [ :way | | log place task |
		log := self newLog.
		place := self newCheckpoint.
		task := self start: [
			[ Transaction atomic: [ | layer held |
				layer := [ Transaction atomicNested: [
					[ CleanupCancellationTest spinAt: place ] ensure: [ Error signal ] ] ].
				way == #cleanup ifTrue: [
					layer ensure: [ CleanupCancellationTest failAndHandleAnotherLayer ] ].
				way == #handler ifTrue: [
					layer on: Error do: [ :e |
						CleanupCancellationTest failAndHandleAnotherLayer.
						e pass ] ].
				held := Transaction atomicNested: [ layer on: Error do: [ :e | e return: e ] ].
				CleanupCancellationTest failAndHandleAnotherLayer.
				held signal ] ]
					on: Error do: [ :e | e return: nil ].
			3 timesRepeat: [ Processor yield ].
			Processor checkCancellation.
			CleanupCancellationTest note: 4 in: log ].
		self assert: (self outcomeOf: task cancelledAt: place) isSucceeded description: way.
		self assert: 4 equals: (log at: 2) ]
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testAFailureInACleanupTheLayersFailureRunsDeliversTheCancellation [
	"ADR-020 E.5: a cleanup that the layer's failure runs fails itself, so another error aborts the
	transaction, and the request is delivered after it. Without the layer the cancellation's mark is
	still there, and the second failure takes its place as the first had."
	#(#layer #transaction) do: [ :way | | log place task outcome |
		log := self newLog.
		place := self newCheckpoint.
		task := self start: [
			[ Transaction atomic: [ | body |
				body := [ [ CleanupCancellationTest spinAt: place ] ensure: [ Error signal ] ].
				(way == #layer ifTrue: [ [ Transaction atomicNested: body ] ] ifFalse: [ body ])
					ensure: [ 1 / 0 ] ] ]
				on: Error do: [ :e | e return: nil ].
			3 timesRepeat: [ Processor yield ].
			Processor checkCancellation.
			CleanupCancellationTest note: 4 in: log ].
		outcome := self outcomeOf: task cancelledAt: place.
		self assert: way == #layer equals: outcome isCancelled.
		self assert: way == #transaction equals: outcome isSucceeded ]
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testAReplacedCancellationOutlivesTheLayerOfItsFailure [
	"The layer's failure is handled in an outer layer, which another error discards, the failure with
	it. The acceptance stays noted: a third error aborts the transaction, and the request is
	delivered after it. The collection between them finds no trace of the discarded failure."
	| log place task |
	log := self newLog.
	place := self newCheckpoint.
	task := self start: [
		[ Transaction atomic: [
			[ Transaction atomicNested: [
				CleanupCancellationTest failALayerAt: place.
				1 / 0 ] ]
				on: ZeroDivide do: [ :e | e return: nil ].
			RuntimeDiagnostics collectGarbage.
			1 / 0 ] ]
				on: ZeroDivide do: [ :e | e return: nil ].
		CleanupCancellationTest note: 4 in: log ].
	self assert: (self outcomeOf: task cancelledAt: place) isCancelled.
	self assert: 0 equals: (log at: 2)
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testACommitAfterAnotherErrorOfAnOuterLayerDeliversNoCancellation [
	"The failure of a layer in a layer is handled there; then another error discards the outer layer
	and is handled in the transaction, which commits: nothing is left to deliver. Records unchanged
	behaviour."
	| log place task |
	log := self newLog.
	place := self newCheckpoint.
	task := self start: [
		Transaction atomic: [
			[ Transaction atomicNested: [
				CleanupCancellationTest failALayerAt: place.
				1 / 0 ] ]
				on: ZeroDivide do: [ :e | e return: nil ].
			log at: 3 put: #published ].
		3 timesRepeat: [ Processor yield ].
		CleanupCancellationTest note: 4 in: log ].
	self assert: (self outcomeOf: task cancelledAt: place) isSucceeded.
	self assert: 4 equals: (log at: 2).
	self assert: #published equals: (log at: 3)
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testARetryRearmsNoCancellationAcceptedOutsideTheTransaction [
	"The cancellation is accepted outside, its cleanup runs the transaction. A layer's failure and a
	conflict there are the cleanup's own: the next attempt runs to its commit. The scope's failure
	takes the cancellation's place then (§8.9), and nothing is delivered after it. Records unchanged
	behaviour."
	| cell log handled task |
	cell := SharedStorage size: 1 initial: 0.
	log := self newLog.
	handled := self newCheckpoint.
	task := self start: [
		CleanupCancellationTest startIn: log.
		[ TaskScope run: [ :scope |
			[ CleanupCancellationTest cancelIn: log ] ensure: [
				Transaction atomic: [
					[ Transaction atomicNested: [ [ 1 ] ensure: [ Error signal ] ] ]
						on: Error do: [ :e | e return: nil ].
					(cell at: 1) = 0 ifTrue: [
						CleanupCancellationTest awaitAConflictOn: cell at: handled ].
					log at: 3 put: #published ].
				CleanupCancellationTest note: 2 in: log.
				Error signal ] ] ]
			on: ScopeFailure do: [ :e | CleanupCancellationTest note: 5 in: log. e return: nil ].
		3 timesRepeat: [ Processor yield ].
		Processor checkCancellation.
		CleanupCancellationTest note: 4 in: log ].
	log at: 1 put: task cancellation.
	Checkpoint await: handled.
	cell at: 1 put: 1.
	self assert: task observation awaitOutcome isSucceeded.
	self assert: 1254 equals: (log at: 2).
	self assert: #published equals: (log at: 3)
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testCleanupsInsideACancellationsCleanup [
	"The handler's return first runs what the cleanup established itself, ensure: and ifCurtailed:,
	each once; then the cancellation goes on."
	| log task |
	log := self newLog.
	task := self start: [
		CleanupCancellationTest startIn: log.
		[ [ CleanupCancellationTest cancelIn: log ] ensure: [
			CleanupCancellationTest note: 2 in: log.
			[ [ Error signal ] ensure: [ CleanupCancellationTest note: 8 in: log ] ]
				ifCurtailed: [ CleanupCancellationTest note: 9 in: log ].
			CleanupCancellationTest note: 3 in: log ] ]
				on: Error do: [ :e | CleanupCancellationTest note: 5 in: log. e return: nil ].
		CleanupCancellationTest note: 4 in: log ].
	self assert: (self outcomeOf: task in: log) isCancelled.
	self assert: 12589 equals: (log at: 2)
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testTheBlockOfIfCurtailedAsACancellationsCleanup [
	"ifCurtailed: runs its block for the cancellation as ensure: does."
	| log task |
	log := self newLog.
	task := self start: [
		CleanupCancellationTest startIn: log.
		[ [ CleanupCancellationTest cancelIn: log ] ifCurtailed: [
			CleanupCancellationTest note: 2 in: log.
			Error signal ] ]
				on: Error do: [ :e | CleanupCancellationTest note: 5 in: log. e return: nil ].
		CleanupCancellationTest note: 4 in: log ].
	self assert: (self outcomeOf: task in: log) isCancelled.
	self assert: 125 equals: (log at: 2)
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
	"§8.5: failure, not a successful cancellation. Records unchanged behaviour."
	| log task |
	log := self newLog.
	task := self start: [
		CleanupCancellationTest startIn: log.
		[ CleanupCancellationTest cancelIn: log ] ensure: [
			CleanupCancellationTest note: 2 in: log.
			Error signal: 'from the cleanup'.
			CleanupCancellationTest note: 3 in: log ].
		CleanupCancellationTest note: 4 in: log ].
	self assert: (self outcomeOf: task in: log) isFailed.
	self assert: 12 equals: (log at: 2)
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testAScopesFailureReplacesTheCancellationItsBodyAccepted [
	"§8.9: an exception escaping the cleanup is a reportable failure of the scope, which takes
	precedence over the cancellation and retains it; the cancellation is not delivered a second time
	because the failure is handled."
	| log task |
	log := self newLog.
	task := self start: [
		CleanupCancellationTest startIn: log.
		[ TaskScope run: [ :scope |
			[ CleanupCancellationTest cancelIn: log ] ensure: [
				CleanupCancellationTest note: 2 in: log.
				Error signal: 'from the cleanup' ] ] ]
				on: ScopeFailure do: [ :e |
					CleanupCancellationTest note: 5 in: log.
					log at: 3 put: e cancellation notNil.
					e return: nil ].
		CleanupCancellationTest note: 4 in: log ].
	self assert: (self outcomeOf: task in: log) isSucceeded.
	self assert: 1254 equals: (log at: 2).
	self assert: (log at: 3)
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testAScopeEstablishesNoFailureFromAWarningOfItsCancelledBody [
	"§8.9: a handled warning is no reportable failure, so the scope's outcome is the cancellation,
	and its unfinished child is cancelled."
	| log task |
	log := self newLog.
	task := self start: [
		CleanupCancellationTest startIn: log.
		[ TaskScope run: [ :scope |
			scope fork: [ [ true ] whileTrue: [ Processor yield ] ].
			[ CleanupCancellationTest cancelIn: log ] ensure: [
				CleanupCancellationTest note: 2 in: log.
				Warning new signal ] ] ]
				on: Warning do: [ :e | CleanupCancellationTest note: 5 in: log. e return: nil ].
		CleanupCancellationTest note: 4 in: log ].
	self assert: (self outcomeOf: task in: log) isCancelled.
	self assert: 125 equals: (log at: 2)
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
	"The scope belongs to the cleanup: its failure is an error of the cleanup, and the cancellation,
	accepted outside the scope, is none its arbitration incorporates."
	| log task |
	log := self newLog.
	task := self start: [
		CleanupCancellationTest startIn: log.
		[ [ CleanupCancellationTest cancelIn: log ] ensure: [
			TaskScope run: [ :scope |
				scope fork: [ CleanupCancellationTest note: 8 in: log ].
				scope join.
				Error signal: 'in the scope' ] ] ]
				on: ScopeFailure do: [ :e | CleanupCancellationTest note: 5 in: log. e return: nil ].
		CleanupCancellationTest note: 4 in: log ].
	self assert: (self outcomeOf: task in: log) isCancelled.
	self assert: 185 equals: (log at: 2)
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
	"§8.7: the cancellation discards what the transaction did, although a handler inside handled its
	cleanup's error."
	| log task place |
	log := self newLog.
	place := self newCheckpoint.
	task := self start: [
		Transaction atomic: [
			log at: 3 put: #published.
			[ [ CleanupCancellationTest spinAt: place ] ensure: [ Error signal ] ]
				on: Error do: [ :e | e return: nil ] ].
		CleanupCancellationTest note: 4 in: log ].
	self assert: (self outcomeOf: task cancelledAt: place) isCancelled.
	self assert: 0 equals: (log at: 2).
	self assert: (log at: 3) isNil
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testANonLocalReturnOutOfACancelledTransaction [
	"§8.5, §8.7: the return does not commit the transaction it would leave."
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
				[ [ CleanupCancellationTest spinAt: place ] ensure: [ Error signal ] ]
					on: Error do: [ :e | e return: nil ] ] ].
		CleanupCancellationTest note: 4 in: log ].
	self assert: (self outcomeOf: task cancelledAt: place) isCancelled.
	self assert: 0 equals: (log at: 2).
	self assert: (log at: 3) isNil
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testATransactionsFailureReplacesTheCancellation [
	"§8.7: an exception escaping the cancellation's cleanup follows the failure-export protocol. The
	transaction is discarded and fails, and what handles its failure goes on. Records unchanged
	behaviour."
	| log task place |
	log := self newLog.
	place := self newCheckpoint.
	task := self start: [
		[ Transaction atomic: [
			log at: 3 put: #published.
			[ CleanupCancellationTest spinAt: place ] ensure: [ Error signal ] ] ]
				on: Error do: [ :e | e return: nil ].
		CleanupCancellationTest note: 4 in: log ].
	self assert: (self outcomeOf: task cancelledAt: place) isSucceeded.
	self assert: 4 equals: (log at: 2).
	self assert: (log at: 3) isNil
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testALayersFailureReplacesTheCancellation [
	"The same at a layer's boundary: the layer is discarded, the transaction handles its failure.
	Records unchanged behaviour."
	| log task place |
	log := self newLog.
	place := self newCheckpoint.
	task := self start: [
		Transaction atomic: [
			log at: 3 put: #published.
			[ Transaction atomicNested: [
				log at: 3 put: #layer.
				[ CleanupCancellationTest spinAt: place ] ensure: [ Error signal ] ] ]
					on: Error do: [ :e | e return: nil ] ].
		CleanupCancellationTest note: 4 in: log ].
	self assert: (self outcomeOf: task cancelledAt: place) isSucceeded.
	self assert: 4 equals: (log at: 2).
	self assert: #published equals: (log at: 3)
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testAFuturesCancellationOutlivesAHandler [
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
	self assert: 125 equals: (log at: 2)
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testAForksCancellationOutlivesAHandler [
	"A structured child keeps the acceptance of its scope's word (ADR-018 E.4)."
	| log task |
	log := self newLog.
	task := self start: [
		CleanupCancellationTest startIn: log.
		TaskScope run: [ :scope |
			scope fork: [
				[ [ CleanupCancellationTest cancelTheOwnerIn: log ] ensure: [
					CleanupCancellationTest note: 2 in: log.
					Error signal ] ]
						on: Error do: [ :e | CleanupCancellationTest note: 5 in: log. e return: nil ].
				CleanupCancellationTest note: 6 in: log ].
			scope join ].
		CleanupCancellationTest note: 4 in: log ].
	self assert: (self outcomeOf: task in: log) isCancelled.
	self assert: 125 equals: (log at: 2)
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testACancellationAJoinDeliversOutlivesAHandler [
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
				Error signal ] ]
					on: Error do: [ :e | CleanupCancellationTest note: 5 in: log. e return: nil ].
			CleanupCancellationTest note: 6 in: log ].
		CleanupCancellationTest note: 4 in: log ].
	[ RuntimeDiagnostics processes anySatisfy: [ :row |
		(row at: 2) = name and: [ (row at: 5) == #scope ] ] ] whileFalse: [ Processor yield ].
	task cancel.
	self assert: task observation awaitOutcome isCancelled.
	self assert: 125 equals: (log at: 2)
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testACallbacksCancellationOutlivesAHandler [
	"The callback of a parallel collection."
	| log task |
	log := self newLog.
	task := self start: [
		CleanupCancellationTest startIn: log.
		#(1) parallelCollect: [ :each |
				[ [ CleanupCancellationTest cancelTheOwnerIn: log ] ensure: [
					CleanupCancellationTest note: 2 in: log.
					Error signal ] ]
						on: Error do: [ :e | CleanupCancellationTest note: 5 in: log. e return: nil ].
				CleanupCancellationTest note: 6 in: log ].
		CleanupCancellationTest note: 4 in: log ].
	self assert: (self outcomeOf: task in: log) isCancelled.
	self assert: 125 equals: (log at: 2)
]

{ #category : #'tests - accepted' }
CleanupCancellationTest >> testACallbacksCancellationOutlivesAHandlerInATransaction [
	"A closed child of the transaction's family (ADR-020 F.1): cancelled, so nothing is committed.
	Records unchanged behaviour."
	| log task place |
	log := self newLog.
	place := self newCheckpoint.
	task := self start: [
		Transaction atomic: [
			log at: 3 put: #published.
			#(1) parallelCollect: [ :each |
				[ [ CleanupCancellationTest spinAt: place ] ensure: [ Error signal ] ]
					on: Error do: [ :e | e return: nil ] ] ].
		CleanupCancellationTest note: 4 in: log ].
	self assert: (self outcomeOf: task cancelledAt: place) isCancelled.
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
	lender := Task execute: [ CleanupCancellationTest lendingIn: exchange ].
	waiter := Task execute: [ CleanupCancellationTest waitFor: aSymbol in: exchange ].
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
CleanupCancellationTest >> testAnActorsTurnsCancellationOutlivesAHandler [
	"§15.6: the turn is cancelled, the actor serves its next message."
	| log control request |
	log := self newLog.
	control := Actor spawn: CleanupCancellationActor.
	request := control reference request: #handleIn: with: log.
	log at: 1 put: request cancellation.
	self assert: request awaitOutcome isCancelled.
	self assert: 125 equals: (log at: 2).
	self assert: #next equals: (control reference request: #next) value.
	control close
]
