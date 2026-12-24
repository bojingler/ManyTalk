"Parallel collections and reductions (spec §8.8–8.10, §11.1–11.7, §12; Companion §2; ADR-018 F.1–F.4,
F.6): the structured-outcome rows of §34.3 that collections and reductions carry.

- F-34.3-005 ('inline callbacks with distinct process identity'): every input position is its
  own logical process — distinct from its siblings, even for equal elements, and from the
  invoker — whose Process and pid stay the same across a park, under either executor.
- F-34.3-067 ('a collection callback observing an already-cancelled future, with no enclosing
  cancellation request'): one callback observes a cancelled future, which signals
  ProducerCancelled in it (§9.3 and §8.8 as revised on 2026-10-19): the callback fails, the
  operation cancels the others and fails, and its invoker — nobody asked to cancel it — handles
  the CollectionFailure and is not cancelled.
- F-34.3-068 and F-34.3-069 ('cancellation-only parallelCollect:' and 'parallelDo:'): the test
  cancels the invoker while a callback holds; the operation neither answers — no partial
  collection, not the receiver — nor signals a failure; it delivers cancellation.
- F-34.3-070 ('cancellation of a required reduction node without substituting an identity or
  operand'): a tree node holds and the test cancels the reduction's invoker; the cancelled node
  makes its dependents unrunnable; nothing receives the initial value or an operand in its place.
  (The sequential fold's leg went with the fold, §12.2 as revised on 2026-10-19.)
- F-34.3-079 ('empty structured operations distinguishing pending requests from accepted
  cancellation'): an empty collection, reduction or scope succeeds while a cancellation request
  is masked and pending, and delivers the request when it is deliverable.

F-34.3-067's cancelled future belongs to a task the test cancelled (cancelledFuture). The
cancellation-only rows cancel the operation's invoker itself while a callback holds: since the
revision, observing another activity's cancellation fails a callback instead of cancelling it,
so a structured child is cancelled only through its operation's own propagation.
Skeletons of WS-D4 (round 1): every test skips with the slices it needs (ADR-018 N)."
Class {
	#name : #ConformanceCollectionTest,
	#superclass : #ConformanceStructuredCase,
	#category : 'Conformance-Structured'
}

{ #category : #support }
ConformanceCollectionTest >> cancelledFuture [
	"The observation of a task the test cancelled: a Future whose outcome is a cancellation,
	which signals ProducerCancelled in whoever asks it for its value (§9.3)."
	| task |
	task := Task execute: [ ConformanceStructuredCase spinUntilCancelled ].
	task cancel.
	^ self settle: task observation
]

{ #category : #tests }
ConformanceCollectionTest >> testEveryPositionIsADistinctLogicalProcess [
	<conforms: 'F-34.3-005'>
	| invoker processes |
	"§34.3 'inline callbacks with distinct process identity' (§11.1: each input position
	establishes one logical callback invocation and one distinct logical process, also when
	execution is sequential, inlined or batched, and two positions containing the same object
	still create distinct invocations; Companion §2.1; ADR-018 F.2–F.3): four positions, three of
	them holding the same object, answer four distinct Process references, none of them the
	invoker's — under the reference executor, which runs them on its one worker, as under the
	parallel one."
	invoker := Processor activeProcess.
	processes := #(#same #same #other #same) parallelCollect: [ :each | Processor activeProcess ].
	self assert: 4 equals: processes size.
	self assert: (processes allSatisfy: [ :each | each class == Process ]).
	self deny: (processes includes: invoker).
	self assert: 4 equals: processes asIdentitySet size
]

{ #category : #tests }
ConformanceCollectionTest >> testACallbacksIdentityAndPidAreStableAcrossAPark [
	<conforms: 'F-34.3-005'>
	| invokerPid pids |
	"§34.3 'inline callbacks with distinct process identity' (Companion §2.2: once an invocation
	is accepted its process identity remains stable through suspension and resumption and through
	lazy materialization; §11.7; ADR-018 F.2: position i is the logical process base + i from
	acceptance on, never reused): each callback names itself, reads its pid from
	RuntimeDiagnostics processes, parks in a sleep and looks again — the same Process and the same
	pid —; the four pids are pairwise distinct and none is the invoker's."
	Processor activeProcess name: 'invoker005'.
	invokerPid := ConformanceStructuredCase pidOfProcessNamed: 'invoker005'.
	pids := (1 to: 4) parallelCollect: [ :i |
		| name before pidBefore |
		name := 'callback005-', i printString.
		Processor activeProcess name: name.
		before := Processor activeProcess.
		pidBefore := ConformanceStructuredCase pidOfProcessNamed: name.
		SystemClock sleepMillis: 1.
		(before == Processor activeProcess and: [ pidBefore = (ConformanceStructuredCase pidOfProcessNamed: name) ])
			ifTrue: [ pidBefore ]
			ifFalse: [ #changedAcrossThePark ] ].
	self assert: 4 equals: pids size.
	self assert: (pids allSatisfy: [ :each | each isInteger ]).
	self assert: 4 equals: pids asSet size.
	self deny: (pids includes: invokerPid)
]

{ #category : #tests }
ConformanceCollectionTest >> testACallbackObservingACancelledFutureFailsTheOperation [
	<conforms: 'F-34.3-067'>
	| log cancelled invoker outcome entries |
	"§34.3 'a collection callback observing an already-cancelled future, with no enclosing
	cancellation request' (§9.3 and §8.8 as revised on 2026-10-19: observing an independent
	producer's cancellation signals the cancelled-producer condition, an ordinary failure of the
	observer; §8.10, §11.6; ADR-011 F.3 as amended, ADR-018 F.4): position 2 asks a cancelled
	future for its value and fails with ProducerCancelled; its siblings, which run until they are
	cancelled, are cancelled by the operation and run their cleanups if they had started; the
	operation signals a CollectionFailure naming that one failure to its invoker — a task the
	test never cancels —, which handles it and ends successfully: the producer's cancellation did
	not become its own."
	log := self newLog.
	cancelled := self cancelledFuture.
	invoker := Task execute: [
		[ [ #(1 2 3) parallelCollect: [ :each |
				each = 2
					ifTrue: [ cancelled value ]
					ifFalse: [
						[ ConformanceStructuredCase spinUntilCancelled ]
							ensure: [ ConformanceStructuredCase logEntry: each in: log ] ] ].
		    ConformanceStructuredCase logEntry: #operationAnswered in: log ]
				on: CollectionFailure
				do: [ :failure |
					ConformanceStructuredCase
						logEntry: (failure failures size = 1 ifTrue: [ #oneFailure ] ifFalse: [ #otherFailures ])
						in: log.
					ConformanceStructuredCase logEntry: failure failures first className in: log.
					failure return: nil ] ]
			ensure: [ ConformanceStructuredCase logEntry: #invokerUnwound in: log ] ].
	outcome := (self settle: invoker observation) awaitOutcome.
	self assert: outcome isSucceeded.
	entries := self entriesOf: log.
	self deny: (entries includes: #operationAnswered).
	self assert: #invokerUnwound equals: entries last.
	self assert: #ProducerCancelled equals: (entries at: entries size - 1).
	self assert: #oneFailure equals: (entries at: entries size - 2).
	self assert: ((entries copyFrom: 1 to: entries size - 3) allSatisfy: [ :each | #(1 3) includes: each ])
]

{ #category : #tests }
ConformanceCollectionTest >> testCancellationOnlyCollectAnswersNothingAndSignalsNoFailure [
	<conforms: 'F-34.3-068'>
	| log invoker |
	"§34.3 'cancellation-only parallelCollect: delivering cancellation without returning a
	partial collection' (§8.9, cancellation-only settlement: no partial result returned as a
	success, no fabricated result for the cancelled invocation, no conversion into a failure;
	§8.6: the operation propagates its invoker's accepted cancellation to the unfinished
	invocations; §11.6: the operation never returns a partial successful collection; ADR-018 F.4):
	positions 1 and 3 answer 10 and 30, position 2 holds until it is cancelled, and once it holds
	the test cancels the invoker. Its parallelCollect: answers nothing — neither #(10 nil 30) nor
	any other Array — and signals nothing its Error handler would see; it delivers cancellation,
	which unwinds the invoker."
	log := self newLog.
	invoker := Task execute: [
		[ [ | results |
			results := #(1 2 3) parallelCollect: [ :each |
				each = 2 ifTrue: [
					ConformanceStructuredCase logEntry: #holding in: log.
					ConformanceStructuredCase spinUntilCancelled ].
				each * 10 ].
			ConformanceStructuredCase logEntry: #answered in: log.
			ConformanceStructuredCase logEntry: results size in: log ]
				on: Error
				do: [ :failure |
					ConformanceStructuredCase logEntry: #failureSignalled in: log.
					failure return: nil ] ]
			ensure: [ ConformanceStructuredCase logEntry: #unwound in: log ] ].
	self waitUntil: [ (self entriesOf: log) includes: #holding ].
	invoker cancel.
	self settle: invoker observation.
	self assert: invoker observation isCancelled.
	self assert: #(#holding #unwound) equals: (self entriesOf: log)
]

{ #category : #tests }
ConformanceCollectionTest >> testACollectionsFailureEndsACancelledInvoker [
	<conforms: 'F-34.3-427'>
	| log invoker failure |
	"§8.9: the invoker waits for its operation when its cancellation is accepted, which cancels the
	invocation that holds; that one fails in its cleanup. The operation's failure is selected: the
	invoker's handler, established before the acceptance, does not run, its cleanup does, and it
	ends as the CollectionFailure, which contains the invocation's failure and retains the
	cancellation."
	log := self newLog.
	invoker := Task execute: [
		[ [ #(1 2 3) parallelCollect: [ :each |
			each = 2 ifTrue: [
				[ ConformanceStructuredCase logEntry: #holding in: log.
				  ConformanceStructuredCase spinUntilCancelled ]
					ensure: [ Error signal: 'the callback' ] ].
			each * 10 ] ]
				ensure: [ ConformanceStructuredCase logEntry: #unwound in: log ] ]
			on: CollectionFailure
			do: [ :e |
				ConformanceStructuredCase logEntry: #failureSignalled in: log.
				e return: nil ].
		ConformanceStructuredCase logEntry: #wentOn in: log ].
	self waitUntil: [ (self entriesOf: log) includes: #holding ].
	invoker cancel.
	self settle: invoker observation.
	self assert: #(#holding #unwound) equals: (self entriesOf: log).
	self assert: invoker observation awaitOutcome isFailed.
	failure := invoker observation awaitOutcome failureDescription.
	self assert: #CollectionFailure equals: failure className.
	self assert: 'the callback' equals: failure causes first messageText.
	self assert: failure retainsCancellation
]

{ #category : #tests }
ConformanceCollectionTest >> testCancellationOnlyDoNeverReportsSuccess [
	<conforms: 'F-34.3-069'>
	| log invoker |
	"§34.3 'cancellation-only parallelDo: not reporting success' (§8.9; §11.6: parallelDo: succeeds
	only when every established invocation completed successfully, so a cancelled invocation makes
	it deliver cancellation; ADR-018 F.1, F.4): position 2 of a parallelDo: holds until it is
	cancelled, and the test cancels the invoker. The operation never answers its receiver — the
	corpus's successful completion value — and signals no failure; it delivers cancellation to
	the invoker."
	log := self newLog.
	invoker := Task execute: [
		[ [ | answer |
			answer := #(1 2 3) parallelDo: [ :each |
				each = 2 ifTrue: [
					ConformanceStructuredCase logEntry: #holding in: log.
					ConformanceStructuredCase spinUntilCancelled ] ].
			ConformanceStructuredCase logEntry: #answered in: log.
			ConformanceStructuredCase logEntry: answer size in: log ]
				on: Error
				do: [ :failure |
					ConformanceStructuredCase logEntry: #failureSignalled in: log.
					failure return: nil ] ]
			ensure: [ ConformanceStructuredCase logEntry: #unwound in: log ] ].
	self waitUntil: [ (self entriesOf: log) includes: #holding ].
	invoker cancel.
	self settle: invoker observation.
	self assert: invoker observation isCancelled.
	self assert: #(#holding #unwound) equals: (self entriesOf: log)
]

{ #category : #tests }
ConformanceCollectionTest >> testACancelledTreeNodeSubstitutesNothing [
	<conforms: 'F-34.3-070'>
	| fixedLog fixedNodeLog associativeLog associativeNodeLog fixed associative |
	"§34.3 'cancellation of a required reduction node without substituting an identity or
	operand' (§12.3: the leaves are initial, then the inputs, paired left to right, an unpaired
	last one promoted; §12.4: the associative contract selects such a tree in M4; §12.7; ADR-018
	F.6): over the leaves 0, 1, 2, 3, 4 the first level pairs (0, 1) and (2, 3) and promotes 4.
	The node (2, 3) holds until it is cancelled, and the test cancels both reductions' invokers;
	both the fixed-tree and the associative reduction deliver cancellation, and every node that
	ran received two leaves as its operands: (2, 3), and (0, 1) if it ran before it was
	cancelled. No node received the initial value in place of the missing result, and no
	dependent node — the one pairing 1 with 5, the root — ran. The node (2, 3) logs into a log of
	its own and every other node into another, so that no two nodes that can run at once append
	to one log (an append is three cell accesses)."
	fixedLog := self newLog.
	fixedNodeLog := self newLog.
	associativeLog := self newLog.
	associativeNodeLog := self newLog.
	fixed := Task execute: [
		#(1 2 3 4)
			parallelReduceFixed: [ :left :right |
				ConformanceStructuredCase logEntry: left -> right in: (left = 2 ifTrue: [ fixedNodeLog ] ifFalse: [ fixedLog ]).
				left = 2 ifTrue: [ ConformanceStructuredCase spinUntilCancelled ].
				left + right ]
			initial: 0 ].
	associative := Task execute: [
		#(1 2 3 4)
			parallelReduce: [ :left :right |
				ConformanceStructuredCase logEntry: left -> right in: (left = 2 ifTrue: [ associativeNodeLog ] ifFalse: [ associativeLog ]).
				left = 2 ifTrue: [ ConformanceStructuredCase spinUntilCancelled ].
				left + right ]
			initial: 0 ].
	self waitUntil: [ (self entriesOf: fixedNodeLog) notEmpty and: [ (self entriesOf: associativeNodeLog) notEmpty ] ].
	fixed cancel.
	associative cancel.
	self settle: fixed observation.
	self settle: associative observation.
	self assert: fixed observation isCancelled.
	self assert: associative observation isCancelled.
	{ fixedNodeLog. associativeNodeLog } do: [ :log | self assert: { 2 -> 3 } equals: (self entriesOf: log) ].
	{ fixedLog. associativeLog } do: [ :log |
		self assert: ((self entriesOf: log) allSatisfy: [ :each | each = (0 -> 1) ]) ]
]

{ #category : #tests }
ConformanceCollectionTest >> testEmptyOperationsSucceedWhileARequestIsMasked [
	<conforms: 'F-34.3-079'>
	| log flag task |
	"§34.3 'empty structured operations distinguishing pending requests from accepted
	cancellation' (§8.4: masking defers delivery, not the request; §8.9: a request merely recorded
	does not defeat a valid successful completion; §10.5 no children; §11.6, §11.9.5, §12.7 empty
	input; ADR-018 F.2: empty input answers after the operation's own cancellation point, a masked
	request is not delivered there): a task unwinds through an ensure: cleanup — an exception
	returned by its handler — and the test cancels it while the cleanup runs masked. In that
	cleanup every empty structured operation succeeds: parallelCollect: and
	parallelCollectTransfer: answer an empty Array, parallelDo: its receiver, the three reductions
	their initial value 7, a scope without forks its body's value. The request stays pending."
	log := self newLog.
	flag := self newFlag.
	task := Task execute: [
		[ [ Error signal: 'unwind through the cleanup' ]
			ensure: [
				ConformanceStructuredCase logEntry: #inCleanup in: log.
				ConformanceStructuredCase waitForFlag: flag.
				ConformanceStructuredCase emptyOperationKinds do: [ :kind |
					ConformanceStructuredCase
						logEntry: (ConformanceStructuredCase describeEmptyResult: (ConformanceStructuredCase emptyOperation: kind first))
						in: log ] ] ]
			on: Error
			do: [ :e | e return: #handled ] ].
	self waitUntil: [ (self entriesOf: log) includes: #inCleanup ].
	task cancel.
	flag at: 1 put: 1.
	self settle: task observation.
	self
		assert: (#(#inCleanup) , (ConformanceStructuredCase emptyOperationKinds collect: [ :kind | kind last ]))
		equals: (self entriesOf: log)
]

{ #category : #tests }
ConformanceCollectionTest >> testEmptyOperationsDeliverADeliverableRequest [
	<conforms: 'F-34.3-079'>
	"§34.3 'empty structured operations distinguishing pending requests from accepted
	cancellation' (§8.2, §8.9; ADR-018 F.2: the operation's own cancellation point precedes its
	empty answer, so a deliverable pending request is delivered there as accepted cancellation),
	the deliverable half: for every empty structured operation a task requests its own
	cancellation through a CancellationCapability the test hands it (§8.11.4) and then runs the
	operation unmasked. The operation delivers the request although it invokes nothing: the task
	is cancelled and never stores the operation's value. Every send is a cancellation point here
	(the safepoint poll at sends, §8.2), so this leg cannot tell the operation's own point from
	the send before it; what it pins is that no empty operation answers once a request is
	deliverable, while the masked leg pins that a pending request does not defeat success."
	ConformanceStructuredCase emptyOperationKinds do: [ :entry | | handoff task |
		handoff := SharedStorage size: 2 initial: nil.
		task := Task execute: [
			[ (handoff at: 1) isNil ] whileTrue: [ Processor yield ].
			(handoff at: 1) cancel.
			handoff at: 2 put: (ConformanceStructuredCase describeEmptyResult: (ConformanceStructuredCase emptyOperation: entry first)).
			#notCancelled ].
		handoff at: 1 put: task cancellation.
		self settle: task observation.
		self assert: task observation isCancelled.
		self assert: (handoff at: 2) isNil ]
]
