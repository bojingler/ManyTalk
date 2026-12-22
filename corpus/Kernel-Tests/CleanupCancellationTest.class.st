"A cancellation and the cleanup of ensure: (spec §8.3-§8.5; ADR-003's notes of slice WS-EN): once
the protected block has been entered its cleanup runs, once and whole, wherever the request arrives.
The runtime masks the cancellation while a cleanup runs, on both of its paths: the unwinder's, after
an error, a non-local return or a delivered cancellation, and the normal one, where ensure: itself
evaluates the cleanup after its receiver completed. Before the slice the normal path was not masked:
a request that arrived with the receiver's last send skipped the cleanup, and one that arrived in
the cleanup cut it off. ifCurtailed: evaluates nothing once its receiver completed.

Every task but the last test's asks for its own cancellation, through the capability the test hands
it in the first element of a shared log, so the place of the request is the same under either
executor, whatever the seed. The log's second element is the trace, a decimal number whose digits
are the places passed: 1 the protected block, 2 the cleanup's begin, 3 its end, 4 the statement
after the ensure:, 5 a place a test names. Spawned blocks reach no state of the test case, which is
process-owned."
Class {
	#name : #CleanupCancellationTest,
	#superclass : #TestCase,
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
	task := Task execute: [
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
	task := Task execute: [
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
	task := Task execute: [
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
	task := Task execute: [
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
	task := Task execute: [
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
	task := Task execute: [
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
	task := Task execute: [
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
	task := Task execute: [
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
	task := Task execute: [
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
	task := Task execute: [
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
	task := Task execute: [ | answer |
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
	task := Task execute: [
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
	task := Task execute: [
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
	task := Task execute: [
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
	task := Task execute: [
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
	task := Task execute: [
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
	task := Task execute: [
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
	task := Task execute: [ | receiver |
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
	task := Task execute: [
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
		task := Task execute: [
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
