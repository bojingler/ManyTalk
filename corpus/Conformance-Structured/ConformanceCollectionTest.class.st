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
- F-34.3-405 and F-34.3-406: the result of a combining invocation that its consumer may not receive
  fails the producer; the consumer settles as cancelled without running. In a transaction the
  parent's handler finds an established sibling's writes and none of the producer's.
  (F-34.3-407, the failure of an operand's delivery, is in ConformanceStructuredExhaustionTest.)
- F-34.3-408 and F-34.3-410 (§11.2 'Empty input', §12.3): an operation over empty input rejects what
  the same operation over one element rejects, a capture or an initial value. So it does a plan's
  footprint, position or destination: two tests without an ID, since F-34.3-409 asks for an answer
  plan as well (§19.12.6).
- F-34.3-902 (§6.8.2, §11.2): a block that takes another number of arguments than the facility gives it
  signals InvalidArgument in the invoking execution, over an empty and over a nonempty collection,
  without being activated and without a process being created.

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
	self assert: #(#holding #unwound) asArray equals: (self entriesOf: log)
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
	self assert: #(#holding #unwound) asArray equals: (self entriesOf: log).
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
	self assert: #(#holding #unwound) asArray equals: (self entriesOf: log)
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

{ #category : #support }
ConformanceCollectionTest class >> operations [
	"The operations of §11.2 that answer without a transfer, each a block over the input, the
	callback — of one argument, or of two for a reduction — and the plan."
	^ {
		#collect -> [ :input :one :two :plan | input parallelCollect: one under: plan ].
		#do -> [ :input :one :two :plan | input parallelDo: one under: plan ].
		#fixedTree -> [ :input :one :two :plan | input parallelReduceFixed: two initial: 7 under: plan ].
		#associative -> [ :input :one :two :plan | input parallelReduce: two initial: 7 under: plan ] }
]

{ #category : #support }
ConformanceCollectionTest >> outcomesOver: anArray under: aPlan log: aLog [
	"What each of the operations signals over anArray under aPlan (faultOf:), in their order; every
	callback logs its run in aLog."
	^ (self class operations collect: [ :each |
		self class faultOf: [
			each value
				valueWithArguments: {
					anArray.
					[ :item | ConformanceStructuredCase logEntry: #ran in: aLog. item ].
					[ :left :right | ConformanceStructuredCase logEntry: #ran in: aLog. left ].
					aPlan } ] ]) asArray
]

{ #category : #tests }
ConformanceCollectionTest >> testAnInadmissibleCaptureIsRejectedOverEmptyInput [
	<conforms: 'F-34.3-408'>
	<expectsBoundaryRejection>
	| owned log |
	"§34.3 'parallelCollect:, parallelDo:, and parallelReduceFixed:initial: over an empty collection
	with a block whose capture is inadmissible for a callback: each rejected as for a collection
	with one element, no callback having run' (§11.2 'Empty input': the captured values are
	snapshotted and validated as for an invocation of the operation; §6.8.3, §6.8.9). The callback
	captures an OrderedCollection of the invoker, a snapshot of a mutable binding that holds one,
	or the invoker itself through self: BoundaryViolation over #() as over #(1), for any receiver."
	owned := OrderedCollection new.
	log := self newLog.
	{ #(). #(1). OrderedCollection new. 5 to: 1 } do: [ :input | | var held |
		held := owned.
		self assert: #BoundaryViolation equals: (self class faultOf: [
			input parallelCollect: [ :each | ConformanceStructuredCase logEntry: owned size in: log ] ]).
		self assert: #BoundaryViolation equals: (self class faultOf: [
			input parallelDo: [ :each | ConformanceStructuredCase logEntry: owned size in: log ] ]).
		self assert: #BoundaryViolation equals: (self class faultOf: [
			input
				parallelReduceFixed: [ :left :right | ConformanceStructuredCase logEntry: owned size in: log. left ]
				initial: 7 ]).
		self assert: #BoundaryViolation equals: (self class faultOf: [
			input
				parallelReduce: [ :left :right | ConformanceStructuredCase logEntry: owned size in: log. left ]
				initial: 7 ]).
		self assert: #BoundaryViolation equals: (self class faultOf: [
			input parallelCollectTransfer: [ :each | TransferResult build: [ Array with: owned size ] ] ]).
		self assert: #BoundaryViolation equals: (self class faultOf: [
			input parallelDo: [ :each | ConformanceStructuredCase logEntry: held size in: log ] under: #(held) ]).
		self assert: #BoundaryViolation equals: (self class faultOf: [
			input parallelDo: [ :each | self log: each in: log ] ]) ].
	self assert: (self entriesOf: log) isEmpty
]

{ #category : #tests }
ConformanceCollectionTest >> testAnInvalidPlanIsRejectedOverEmptyInput [
	<conforms: 'F-34.3-409'>
	| region data range gone foreign sealed answering log before rejected |
	"§34.3 'the same operations over an empty collection with an answer plan whose argument is
	inadmissible for a child, and with an authority plan that names an invalid footprint or assigns a
	grant to a position that does not exist: each rejected before returning, with no grant
	established' (§19.12.6: an answer plan's arguments are validated for the child; §11.2 'Empty
	input': the plan's registrations, the issuer's authority and its overlap restrictions are
	validated, §4.16.3; a plan that assigns a grant to a position the input does not have is rejected;
	§4.21.2: the destination of an allocation request). Every operation answers over #() what it answers over #(1): an unregistered
	footprint InvalidFootprint in each assignment, the footprint of another process's region
	OwnershipError, a footprint lent twice InvalidFootprint, a sealed destination RegionSealed, and
	exclusiveEach: with one footprint more than the input has positions InvalidArgument, and an answer
	plan that holds an Array of the issuer's BoundaryViolation, alone and beside a request. No callback
	runs and no lease is left. A valid plan is accepted over #() as well."
	region := OwnedRegion create.
	data := region allocateDuring: [ Array new: 2 ].
	range := region registerRangeOf: data from: 1 length: 2.
	gone := region registerRangeOf: (region allocateDuring: [ Array new: 1 ]) from: 1 length: 1.
	region unregister: gone.
	foreign := [ OwnedRegion create control wholeRegionFootprint ] future value.
	sealed := OwnedRegion create.
	TransferUnit define: sealed.
	answering := AnswerPlan on: ZeroDivide choose: #use with: { Array new: 1 }.
	log := self newLog.
	before := self liveLeasesOf: self ledgerFootprint.
	rejected := {
		(BorrowRequest exclusive: gone) -> #InvalidFootprint.
		(BorrowRequest readOnly: gone) -> #InvalidFootprint.
		(BorrowRequest sequential: gone) -> #InvalidFootprint.
		(BorrowRequest exclusive: foreign) -> #OwnershipError.
		(BorrowRequest readOnly: foreign) -> #OwnershipError.
		((BorrowRequest exclusive: range) , (BorrowRequest readOnly: range)) -> #InvalidFootprint.
		(AllocationRequest into: sealed named: #growth) -> #RegionSealed.
		answering -> #BoundaryViolation.
		((BorrowRequest exclusive: range) , answering) -> #BoundaryViolation }.
	rejected do: [ :each |
		#(#() #(1)) do: [ :input |
			(self outcomesOver: input under: each key log: log) do: [ :outcome |
				self assert: each value equals: outcome ] ] ].
	#(#() #(1)) do: [ :input |
		(self
			outcomesOver: input
			under: (BorrowRequest exclusiveEach: ((0 to: input size) collect: [ :i | range ]) asArray)
			log: log) do: [ :outcome | self assert: #InvalidArgument equals: outcome ] ].
	self assert: (self entriesOf: log) isEmpty.
	self assert: before equals: (self liveLeasesOf: self ledgerFootprint).
	{ BorrowRequest exclusive: range.
	  BorrowRequest readOnly: range.
	  BorrowRequest sequential: range.
	  BorrowRequest exclusiveEach: #().
	  AllocationRequest into: region named: #growth.
	  AllocationRequest private } do: [ :plan |
		self assert: #(#ok #ok #ok #ok) asArray equals: (self outcomesOver: #() under: plan log: log) ].
	self assert: (self entriesOf: log) isEmpty.
	self assert: before equals: (self liveLeasesOf: self ledgerFootprint).
	data at: 1 put: #owner.
	self assert: #owner equals: (data at: 1)
]

{ #category : #tests }
ConformanceCollectionTest >> testARequestThroughANondelegableLeaseIsRejectedOverEmptyInput [
	| region log |
	"§11.2 'Empty input' as in testAnInvalidPlanIsRejectedOverEmptyInput (the issuer's authority; §4.22.2: a nondelegable lease permits no descendant lease): a child
	requests a descendant of its nondelegable lease, over #() and over #(1): OwnershipError. Through
	a delegable lease the empty collection answers."
	region := OwnedRegion create.
	log := self newLog.
	{ (AllocationRequest into: region named: #growth) nondelegable. AllocationRequest into: region named: #growth } do: [ :request |
		TaskScope run: [ :scope |
			scope
				fork: [ :authority | | growth |
					growth := authority allocationNamed: #growth.
					#(#() #(1)) do: [ :input |
						ConformanceStructuredCase
							logEntry: (ConformanceStructuredCase faultOf: [
								input parallelCollect: [ :i :a | i ] under: (AllocationRequest fromLease: growth named: #growth) ])
							in: log ] ]
				under: request.
			scope join ] ].
	self assert: #(#OwnershipError #OwnershipError #ok #ok) asArray equals: (self entriesOf: log)
]

{ #category : #tests }
ConformanceCollectionTest >> testTheInitialValueIsValidatedOverEmptyInput [
	<conforms: 'F-34.3-410'>
	| log initial script |
	"§34.3 'parallelReduceFixed:initial: over an empty collection: an initial that is inadmissible as
	a leaf operand rejected, and an admissible initial answered itself, no combining invocation and
	no logical process having been created' (§11.2, §12.3, §12.6, §12.7): an OrderedCollection of the
	invoker crosses to no combining invocation, so it is BoundaryViolation over #() as over #(1), in
	both contracts. A SharedStorage is answered itself. The script's trace starts with it: no
	operation has reached its admission and no invocation has started, as the reduction over #(1)
	then does."
	log := self newLog.
	{ #(). #(1). OrderedCollection new } do: [ :input |
		self assert: #BoundaryViolation equals: (self class faultOf: [
			input
				parallelReduceFixed: [ :left :right | ConformanceStructuredCase logEntry: #ran in: log. 1 ]
				initial: OrderedCollection new ]).
		self assert: #BoundaryViolation equals: (self class faultOf: [
			input
				parallelReduce: [ :left :right | ConformanceStructuredCase logEntry: #ran in: log. 1 ]
				initial: OrderedCollection new ]) ].
	initial := SharedStorage size: 1 initial: 0.
	script := ScheduleScript named: #emptyReduction.
	script checkpoint: #emptyInputAnswered.
	self runSchedule: script during: [
		self assert: initial == (#() parallelReduceFixed: [ :left :right | ConformanceStructuredCase logEntry: #ran in: log. left ] initial: initial).
		self assert: initial == (#() parallelReduce: [ :left :right | ConformanceStructuredCase logEntry: #ran in: log. left ] initial: initial).
		Checkpoint reach: #emptyInputAnswered.
		self assert: #(0 0) asArray equals: (self arrivalsAt: #(#collectionBeforeAdmission #callbackStarted)).
		self assert: (self entriesOf: log) isEmpty.
		self assert: initial == (#(1) parallelReduceFixed: [ :left :right | left ] initial: initial).
		self assert: #(1 1) asArray equals: (self arrivalsAt: #(#collectionBeforeAdmission #callbackStarted)) ]
]

{ #category : #support }
ConformanceCollectionTest >> arrivalsAt: anArray [
	"How often each checkpoint in anArray was reached since the script was installed."
	| trace |
	trace := RuntimeDiagnostics checkpointTrace.
	^ (anArray collect: [ :name | trace count: [ :each | each == name ] ]) asArray
]

{ #category : #tests }
ConformanceCollectionTest >> testAnInadmissibleOperandFailsItsProducer [
	<conforms: 'F-34.3-405'>
	| cells failure |
	"§34.3 'a combining invocation returning a result inadmissible for the invocation that consumes
	it: the producing invocation failing with a safe boundary failure, the consuming invocation
	settling as cancelled without running, and the reduction signaling failure with that one
	combining failure' (§12.6 with its example, §12.7): over the leaves 0, 1, 2, 3 the node (0 1)
	answers a mutable OrderedCollection, which may not cross to the root node. The reduction fails
	with one combining failure, at the node's position 1, and no operation-level failure; the root
	node has not run and is the cancellation the failure retains. What the producer published
	outside a transaction remains."
	cells := SharedStorage size: 2 initial: #none.
	failure := [ #(1 2 3)
		parallelReduceFixed: [ :left :right |
			left = 0
				ifTrue: [ cells at: 1 put: #ran. OrderedCollection new ]
				ifFalse: [
					left = 2
						ifTrue: [ 5 ]
						ifFalse: [ cells at: 2 put: #ran. 6 ] ] ]
		initial: 0 ]
		on: ReductionFailure
		do: [ :f | f return: f ].
	self assert: #fixedTree equals: failure kind.
	self assert: #(1) asArray equals: failure positions.
	self assert: #BoundaryViolation equals: failure failures first className.
	self assert: failure operationFailures isEmpty.
	self assert: failure cancellation notNil.
	self assert: #ran equals: (cells at: 1).
	self assert: #none equals: (cells at: 2)
]

{ #category : #tests }
ConformanceCollectionTest >> testParentRecoveryFindsTheEstablishedSiblingOfAnInadmissibleOperand [
	<conforms: 'F-34.3-406'>
	| cells seen |
	"§34.3 'the same reduction inside a transaction with a recovering parent handler: the producing
	invocation's writes absent, an established sibling's writes present, and no write of the
	consuming invocation' (§12.6 'Parent recovery finds', §16.7.8, §20.4): the outcomes are
	established in left-to-right postorder, so the node (0 1) is an established success when the
	node (2 3) answers the inadmissible operand. The handler in the transaction body reads the
	first node's write and neither of the others, and the commit publishes the same."
	cells := SharedStorage size: 3 initial: #none.
	seen := Transaction atomic: [
		| failure |
		failure := [ #(1 2 3)
			parallelReduceFixed: [ :left :right |
				left = 0
					ifTrue: [ cells at: 1 put: #written. 1 ]
					ifFalse: [
						left = 2
							ifTrue: [ cells at: 2 put: #written. OrderedCollection new ]
							ifFalse: [ cells at: 3 put: #written. 6 ] ] ]
			initial: 0 ]
			on: ReductionFailure
			do: [ :f | f return: f ].
		{ failure positions first. failure positions size. failure failures first className. failure operationFailures size.
		  cells at: 1. cells at: 2. cells at: 3 } ].
	self assert: { 2. 1. #BoundaryViolation. 0. #written. #none. #none } equals: seen.
	self assert: #(#written #none #none) asArray equals: ((1 to: 3) collect: [ :i | cells at: i ]) asArray
]

{ #category : #fixture }
ConformanceCollectionTest >> numberOfANewProcess [
	"The pid of a process that is created now. The runtime numbers every process that it creates, each
	invocation of a parallel operation too, one after the other, and gives no number twice."
	^ [ Processor activeProcess name: 'numberOfANewProcess'.
		(RuntimeDiagnostics processes select: [ :each | (each at: 2) = 'numberOfANewProcess' ])
			inject: 0
			into: [ :last :each | last max: (each at: 1) ] ] future value
]

{ #category : #fixture }
ConformanceCollectionTest >> processesCreatedBy: aBlock [
	"The least of ten evaluations: an actor's turn that begins meanwhile has a number as well."
	| var least |
	least := 1000000.
	10 timesRepeat: [
		| first |
		first := self numberOfANewProcess.
		aBlock value.
		least := least min: self numberOfANewProcess - first - 1 ].
	^ least
]

{ #category : #tests }
ConformanceCollectionTest >> testAWrongNumberOfArgumentsStartsNothing [
	"The error is signalled in the process that sends the message, whether there are elements or not; no
	process is created, and the block is not activated."
	<conforms: 'F-34.3-902'>
	| cell |
	self assert: 0 equals: (self processesCreatedBy: [ ]).
	self assert: 1 equals: (self processesCreatedBy: [ [ 1 ] future value ]).
	self assert: 2 equals: (self processesCreatedBy: [ (Array with: 2 with: 1) parallelCollect: [ :x | x ] ]).
	cell := SharedStorage size: 1 initial: #untouched.
	{
		[ [ :x | cell at: 1 put: #activated ] future ].
		[ (Array new: 0) parallelCollect: [ cell at: 1 put: #activated ] ].
		[ (Array with: 2 with: 1) parallelCollect: [ cell at: 1 put: #activated ] ].
		[ (Array new: 0) parallelSort: [ :a | cell at: 1 put: #activated. true ] ].
		[ (Array with: 2 with: 1) parallelSort: [ :a | cell at: 1 put: #activated. true ] ]
	} doWithIndex: [ :each :index |
		self
			assert: index -> 0
			equals: index -> (self processesCreatedBy: [
				self
					assert: index -> InvalidArgument
					equals: index -> ([ each value. nil ] on: Error do: [ :error | error return: error class ]) ]) ].
	self assert: #untouched equals: (cell at: 1)
]
