"Parallel collections and reductions (spec §8.8–8.10, §11.1–11.7, §12; Companion §2; ADR-018 F.1–F.4,
F.6): the structured-outcome rows of §34.3 that collections and reductions carry.

- F-34.3-005 ('inline callbacks with distinct process identity'): every input position is its
  own logical process — distinct from its siblings, even for equal elements, and from the
  invoker — whose Process and pid stay the same across a park, under either executor.
- F-34.3-067 ('a collection callback observing an already-cancelled future, with no enclosing
  cancellation request'): one callback observes a cancelled future and is cancelled by that
  observation (§8.8), which cancels the operation and delivers cancellation to an invoker nobody
  asked to cancel.
- F-34.3-068 and F-34.3-069 ('cancellation-only parallelCollect:' and 'parallelDo:'): such an
  operation neither answers — no partial collection, not the receiver — nor signals a failure; it
  delivers cancellation.
- F-34.3-070 ('cancellation of a required reduction node without substituting an identity or
  operand'): a cancelled fold or tree node makes its dependents unrunnable; nothing receives the
  initial value or an operand in its place.
- F-34.3-079 ('empty structured operations distinguishing pending requests from accepted
  cancellation'): an empty collection, reduction or scope succeeds while a cancellation request
  is masked and pending, and delivers the request when it is deliverable.

The cancelled futures the callbacks observe belong to tasks the test cancelled (cancelledFuture).
Skeletons of WS-D4 (round 1): every test skips with the slices it needs (ADR-018 N)."
Class {
	#name : #ConformanceCollectionTest,
	#superclass : #ConformanceStructuredCase,
	#category : 'Conformance-Structured'
}

{ #category : #support }
ConformanceCollectionTest >> cancelledFuture [
	"The observation of a task the test cancelled: a Future whose outcome is a cancellation,
	which delivers that cancellation to whoever asks it for its value (§8.8)."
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
	self skip: 'needs WS-F3.3 (ADR-018 N)'.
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
	self skip: 'needs WS-F3.3 (ADR-018 N)'.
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
ConformanceCollectionTest >> testACallbackObservingACancelledFutureCancelsTheOperation [
	<conforms: 'F-34.3-067'>
	| log cancelled invoker outcome |
	"§34.3 'a collection callback observing an already-cancelled future, with no enclosing
	cancellation request' (§8.8: outcome-mediated cancellation needs no request against the
	observing process; §8.10: an established cancellation of a required child makes successful
	completion unavailable and the facility cancels the unfinished children; §11.6; ADR-018 F.4):
	position 2 asks a cancelled future for its value and is cancelled by that observation; its
	siblings, which run until they are cancelled, are cancelled by the operation and run their
	cleanups if they had started; the operation delivers cancellation to its invoker — a task the
	test never cancels — which never reaches the statement after the operation. Its outcome is a
	cancellation, not a failure."
	self skip: 'needs WS-F3.3 (ADR-018 N)'.
	log := self newLog.
	cancelled := self cancelledFuture.
	invoker := Task execute: [
		[ #(1 2 3) parallelCollect: [ :each |
			each = 2
				ifTrue: [ cancelled value ]
				ifFalse: [
					[ ConformanceStructuredCase spinUntilCancelled ]
						ensure: [ ConformanceStructuredCase logEntry: each in: log ] ] ].
		  ConformanceStructuredCase logEntry: #operationAnswered in: log ]
			ensure: [ ConformanceStructuredCase logEntry: #invokerUnwound in: log ] ].
	outcome := (self settle: invoker observation) awaitOutcome.
	self assert: outcome isCancelled.
	self deny: outcome isFailed.
	self deny: ((self entriesOf: log) includes: #operationAnswered).
	self assert: #invokerUnwound equals: (self entriesOf: log) last.
	self assert: ((self entriesOf: log) allSatisfy: [ :each | #(1 3 #invokerUnwound) includes: each ])
]

{ #category : #tests }
ConformanceCollectionTest >> testCancellationOnlyCollectAnswersNothingAndSignalsNoFailure [
	<conforms: 'F-34.3-068'>
	| log cancelled invoker |
	"§34.3 'cancellation-only parallelCollect: delivering cancellation without returning a
	partial collection' (§8.9, cancellation-only settlement: no partial result returned as a
	success, no fabricated result for the cancelled invocation, no conversion into a failure;
	§11.6: the operation never returns a partial successful collection; ADR-018 F.4): positions 1
	and 3 answer 10 and 30, position 2 observes a cancelled future. The invoker's parallelCollect:
	answers nothing — neither #(10 nil 30) nor any other Array — and signals nothing its Error
	handler would see; it delivers cancellation, which unwinds the invoker."
	self skip: 'needs WS-F3.3 (ADR-018 N)'.
	log := self newLog.
	cancelled := self cancelledFuture.
	invoker := Task execute: [
		[ [ | results |
			results := #(1 2 3) parallelCollect: [ :each |
				each = 2 ifTrue: [ cancelled value ].
				each * 10 ].
			ConformanceStructuredCase logEntry: #answered in: log.
			ConformanceStructuredCase logEntry: results size in: log ]
				on: Error
				do: [ :failure |
					ConformanceStructuredCase logEntry: #failureSignalled in: log.
					failure return: nil ] ]
			ensure: [ ConformanceStructuredCase logEntry: #unwound in: log ] ].
	self settle: invoker observation.
	self assert: invoker observation isCancelled.
	self assert: #(#unwound) equals: (self entriesOf: log)
]

{ #category : #tests }
ConformanceCollectionTest >> testCancellationOnlyDoNeverReportsSuccess [
	<conforms: 'F-34.3-069'>
	| log cancelled invoker |
	"§34.3 'cancellation-only parallelDo: not reporting success' (§8.9; §11.6: parallelDo: succeeds
	only when every established invocation completed successfully, so a cancelled invocation makes
	it deliver cancellation; ADR-018 F.1, F.4): position 2 of a parallelDo: observes a cancelled
	future. The operation never answers its receiver — the corpus's successful completion value —
	and signals no failure; it delivers cancellation to the invoker."
	self skip: 'needs WS-F3.3 (ADR-018 N)'.
	log := self newLog.
	cancelled := self cancelledFuture.
	invoker := Task execute: [
		[ [ | answer |
			answer := #(1 2 3) parallelDo: [ :each | each = 2 ifTrue: [ cancelled value ] ].
			ConformanceStructuredCase logEntry: #answered in: log.
			ConformanceStructuredCase logEntry: answer size in: log ]
				on: Error
				do: [ :failure |
					ConformanceStructuredCase logEntry: #failureSignalled in: log.
					failure return: nil ] ]
			ensure: [ ConformanceStructuredCase logEntry: #unwound in: log ] ].
	self settle: invoker observation.
	self assert: invoker observation isCancelled.
	self assert: #(#unwound) equals: (self entriesOf: log)
]

{ #category : #tests }
ConformanceCollectionTest >> testACancelledFoldNodeSubstitutesNothing [
	<conforms: 'F-34.3-070'>
	| log cancelled invoker |
	"§34.3 'cancellation of a required reduction node without substituting an identity or
	operand' (§12.2: accumulator i + 1 is block(accumulator i, input i), one invocation per
	position; §12.7: a cancelled combining invocation supplies neither the initial value nor an
	identity element nor an operand, and a dependent node that cannot execute justifies no
	success; ADR-018 F.6): the fold node of input 2 observes a cancelled future. The fold
	delivers cancellation; the nodes that ran received exactly the recurrence's arguments — 0 and
	1, then 1 and 2 — and the nodes of inputs 3 and 4, which depended on the cancelled one, never
	ran: nothing received the initial value again or a substitute accumulator."
	self skip: 'needs WS-F3.4 (ADR-018 N)'.
	log := self newLog.
	cancelled := self cancelledFuture.
	invoker := Task execute: [
		#(1 2 3 4)
			parallelFold: [ :acc :each |
				ConformanceStructuredCase logEntry: acc -> each in: log.
				each = 2 ifTrue: [ cancelled value ].
				acc + each ]
			initial: 0 ].
	self settle: invoker observation.
	self assert: invoker observation isCancelled.
	self assert: { 0 -> 1. 1 -> 2 } equals: (self entriesOf: log)
]

{ #category : #tests }
ConformanceCollectionTest >> testACancelledTreeNodeSubstitutesNothing [
	<conforms: 'F-34.3-070'>
	| fixedLog associativeLog cancelled fixed associative |
	"§34.3 'cancellation of a required reduction node without substituting an identity or
	operand' (§12.3: the leaves are initial, then the inputs, paired left to right, an unpaired
	last one promoted; §12.4: the associative contract selects such a tree in M4; §12.7; ADR-018
	F.6): over the leaves 0, 1, 2, 3, 4 the first level pairs (0, 1) and (2, 3) and promotes 4.
	The node (2, 3) observes a cancelled future; both the fixed-tree and the associative
	reduction deliver cancellation, and every node that ran received two leaves as its operands:
	(2, 3), and (0, 1) if it ran before it was cancelled. No node received the initial value in
	place of the missing result, and no dependent node — the one pairing 1 with 5, the root —
	ran."
	self skip: 'needs WS-F3.4 (ADR-018 N)'.
	fixedLog := self newLog.
	associativeLog := self newLog.
	cancelled := self cancelledFuture.
	fixed := Task execute: [
		#(1 2 3 4)
			parallelReduceFixed: [ :left :right |
				ConformanceStructuredCase logEntry: left -> right in: fixedLog.
				left = 2 ifTrue: [ cancelled value ].
				left + right ]
			initial: 0 ].
	associative := Task execute: [
		#(1 2 3 4)
			parallelReduce: [ :left :right |
				ConformanceStructuredCase logEntry: left -> right in: associativeLog.
				left = 2 ifTrue: [ cancelled value ].
				left + right ]
			initial: 0 ].
	self settle: fixed observation.
	self settle: associative observation.
	self assert: fixed observation isCancelled.
	self assert: associative observation isCancelled.
	{ fixedLog. associativeLog } do: [ :log |
		self assert: ((self entriesOf: log) includes: 2 -> 3).
		self assert: ((self entriesOf: log) allSatisfy: [ :each | each = (0 -> 1) or: [ each = (2 -> 3) ] ]) ]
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
	self skip: 'needs WS-F3.1, WS-F3.3, WS-F3.4 and WS-F3.5 (ADR-018 N)'.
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
	self skip: 'needs WS-F3.1, WS-F3.3, WS-F3.4 and WS-F3.5 (ADR-018 N)'.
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
