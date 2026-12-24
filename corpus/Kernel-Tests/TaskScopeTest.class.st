"The kernel's tests of task scopes (spec §10, §8.6–8.10, §27.6.4–27.6.7; ADR-018 E, D.5; WS-F3):
forks, the join and its delivery — the scope, a ScopeFailure by position, outcome-mediated
cancellation —, scoped results before and after settlement, the exit protocol of §10.8 — the
children settled before run: answers, a body's Error turned into a ScopeFailure with that cause
below the boundary, a caught join failure not signalled again, repeated joins over the identical
failures —, the cancellation linkage of E.4 (the owner's cancellation reaches the children before
the owner settles), the owner's cancel beside a body failure and beside its own cancellation
(§10.8), the scope's state, condition and recorded outcome before and after exit (§10.9), the
owner-bound handle, the inherited bindings of E.9 and the injection rows 1, 2 and 7 of §27.6.10
(skipped without the cargo feature fault-injection). The conformance rows these shapes serve live
in Conformance-Structured and Conformance-Exhaustion."
Class {
	#name : #TaskScopeTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #fixture }
TaskScopeTest >> failAt: pointSymbol class: classSymbol operation: operationSymbol during: aBlock [
	"Run aBlock under the governor of RuntimeFaultInjection (nth: 1), skip without the feature,
	fail when the injection point was never reached."
	| fired |
	fired := RuntimeFaultInjection failAt: pointSymbol class: classSymbol operation: operationSymbol nth: 1 during: aBlock.
	fired == #notAvailable ifTrue: [ self skip: 'needs feature fault-injection' ].
	self assert: fired == true description: 'the injection point was never reached'
]

{ #category : #fixture }
TaskScopeTest >> requireFaultInjection [
	"Skip the test, before any scope opens, in an image without the fault hook: a skip inside a
	scope's body ends the body with an unhandled exception, which the exit delivers as a
	ScopeFailure (§10.8, E.6), not as a skip."
	(RuntimeFaultInjection failAt: #beforeCompoundAcceptance class: #admission operation: #scopeRun nth: 1 during: [ nil ]) == #notAvailable
		ifTrue: [ self skip: 'needs feature fault-injection' ]
]

{ #category : #fixture }
TaskScopeTest >> returnEarlyFrom: aSymbol [
	"A non-local return out of a scope's body: it takes effect after the exit protocol (§10.8)."
	TaskScope run: [ :scope |
		scope fork: [ 1 ].
		^ aSymbol ].
	^ #late
]

{ #category : #fixture }
TaskScopeTest >> unsettledOfTheOpenScope [
	"The unsettled members of the one open task scope (RuntimeDiagnostics scopes, ADR-018 K)."
	^ (RuntimeDiagnostics scopes detect: [ :row | (row at: 1) == #scope and: [ (row at: 2) == #open ] ]) at: 5
]

{ #category : #fixture }
TaskScopeTest >> waitFor: aReference at: anIndex [
	"Yield until cell anIndex of a shared log holds something (a child has reached its wait)."
	[ (aReference at: anIndex) isNil ] whileTrue: [ Processor yield ]
]

{ #category : #tests }
TaskScopeTest >> testForksRunAndTheJoinAnswersTheScope [
	"§10.1–10.3, §10.7: each fork a child; the join answers the scope once every child settled."
	| answer |
	answer := TaskScope run: [ :scope |
		| first second joined |
		first := scope fork: [ 3 + 4 ].
		second := scope fork: [ 6 * 7 ].
		joined := scope join.
		{ joined == scope. first value. second value. scope state. scope isSettled } ].
	self assert: (answer at: 1).
	self assert: 7 equals: (answer at: 2).
	self assert: 42 equals: (answer at: 3).
	self assert: #settled equals: (answer at: 4).
	self assert: (answer at: 5)
]

{ #category : #tests }
TaskScopeTest >> testRunAnswersOnlyAfterItsChildrenSettled [
	"§10.8: a body that returns without a join still settles every child before run: answers."
	| log result |
	log := SharedStorage size: 1 initial: nil.
	result := TaskScope run: [ :scope |
		scope fork: [ 5 timesRepeat: [ Processor yield ]. log at: 1 put: #done ].
		#body ].
	self assert: #body equals: result.
	self assert: #done equals: (log at: 1)
]

{ #category : #tests }
TaskScopeTest >> testAResultIsObservedOnceItsForkHasSettled [
	"§10.3 as revised on 2026-10-19, E.7 as amended: a result request waits for its fork, not for
	the scope; state and isSettled tell without waiting; the scope stays open to further forks."
	| flag |
	flag := SharedStorage size: 1 initial: 0.
	TaskScope run: [ :scope |
		| waiting quick answer later |
		waiting := scope fork: [ [ (flag at: 1) = 0 ] whileTrue: [ Processor yield ]. #waited ].
		quick := scope fork: [ 1 ].
		answer := quick value.
		self assert: 1 equals: answer.
		self assert: quick outcome isSucceeded.
		self assert: quick isSettled.
		self assert: #completed equals: quick state.
		self deny: waiting isSettled.
		self assert: #pending equals: waiting state.
		later := scope fork: [ answer + 1 ].
		self assert: 2 equals: later value.
		flag at: 1 put: 1.
		self assert: #waited equals: waiting value.
		scope join.
		self assert: 1 equals: quick value.
		self assert: 1 equals: quick outcome result ]
]

{ #category : #tests }
TaskScopeTest >> testAChildFailureIsDeliveredByTheJoinByPosition [
	"§10.5, §10.7, D.5: a ScopeFailure carrying the child failures ordered by fork position,
	1-based: the second fork is position 2."
	| failure |
	failure := TaskScope run: [ :scope |
		scope fork: [ 1 ].
		scope fork: [ 1 / 0 ].
		[ scope join. nil ] on: ScopeFailure do: [ :f | f return: f ] ].
	self assert: failure class == ScopeFailure.
	self assert: #scope equals: failure kind.
	self assert: 1 equals: failure failures size.
	self assert: #(2) asArray equals: failure positions.
	self assert: #ZeroDivide equals: failure failures first className.
	self assert: failure cause isNil.
	self assert: failure operationFailures isEmpty.
	self assert: 0 equals: failure omitted.
	self deny: failure isTruncated
]

{ #category : #tests }
TaskScopeTest >> testFailedResultsSignalNoResult [
	"§10.3: a failed fork's result signals NoResult — an observation error carrying its Outcome."
	TaskScope run: [ :scope |
		| failed |
		failed := scope fork: [ 1 / 0 ].
		[ scope join ] on: ScopeFailure do: [ :f | f return: nil ].
		self assert: failed outcome isFailed.
		[ failed value. self fail: 'a failed fork has no result' ]
			on: NoResult
			do: [ :n |
				self assert: n isFailed.
				self deny: n isCancelled.
				self assert: #ZeroDivide equals: n failureDescription className.
				n return: nil ] ]
]

{ #category : #tests }
TaskScopeTest >> testACaughtJoinFailureIsNotSignalledAgainAtExit [
	"F-34.3-073's shape (§10.8): the exit observes only an undelivered outcome."
	| answer |
	answer := TaskScope run: [ :scope |
		scope fork: [ 1 / 0 ].
		[ scope join ] on: ScopeFailure do: [ :f | f return: nil ].
		#survived ].
	self assert: #survived equals: answer
]

{ #category : #tests }
TaskScopeTest >> testRepeatedJoinsReobserveTheIdenticalFailures [
	"F-34.3-074's shape (§10.7): a fresh ScopeFailure per delivery over the identical failures
	Array, in the same order, and no child runs again."
	| runs pair |
	runs := SharedStorage size: 1 initial: 0.
	pair := TaskScope run: [ :scope |
		| first second |
		scope fork: [ runs at: 1 put: (runs at: 1) + 1. 1 / 0 ].
		first := [ scope join. nil ] on: ScopeFailure do: [ :f | f return: f ].
		second := [ scope join. nil ] on: ScopeFailure do: [ :f | f return: f ].
		{ first. second } ].
	self deny: pair first == pair last.
	self assert: pair first failures == pair last failures.
	self assert: pair first positions equals: pair last positions.
	self assert: 1 equals: (runs at: 1)
]

{ #category : #tests }
TaskScopeTest >> testANewBodyFailureAfterACaughtJoinFailureCarriesNoChildEntries [
	"F-34.3-075's shape (§10.8): the new failure is reportable; the delivered child failures are
	not added again."
	| failure |
	failure := [ TaskScope run: [ :scope |
			scope fork: [ 1 / 0 ].
			[ scope join ] on: ScopeFailure do: [ :f | f return: nil ].
			Error signal: 'later' ] ]
		on: ScopeFailure
		do: [ :f | f return: f ].
	self assert: 'later' equals: failure cause messageText.
	self assert: failure failures isEmpty
]

{ #category : #tests }
TaskScopeTest >> testAnErrorEscapingTheBodyBecomesAScopeFailureBelowTheBoundary [
	"E.6, §10.8: handler search does not continue below the boundary; handlers inside the body
	still see the original error."
	| failure |
	failure := [ TaskScope run: [ :scope | scope fork: [ 2 ]. 1 / 0 ] ]
		on: ZeroDivide, ScopeFailure
		do: [ :e | e return: e ].
	self assert: failure class == ScopeFailure.
	self assert: failure cause class == ZeroDivide.
	self assert: failure failures isEmpty.
	self assert: 7 equals: (TaskScope run: [ :scope | [ 1 / 0 ] on: ZeroDivide do: [ :e | e return: 7 ] ])
]

{ #category : #tests }
TaskScopeTest >> testAnUndeliveredChildFailureJoinsTheBodyFailure [
	"§10.8 'Failure B | Any': the scope failure contains B and the undelivered child failures."
	| failure |
	failure := [ TaskScope run: [ :scope |
			scope fork: [ 1 / 0 ].
			[ self unsettledOfTheOpenScope > 0 ] whileTrue: [ Processor yield ].
			Error signal: 'body' ] ]
		on: ScopeFailure
		do: [ :f | f return: f ].
	self assert: 'body' equals: failure cause messageText.
	self assert: 1 equals: failure failures size
]

{ #category : #tests }
TaskScopeTest >> testAnUncaughtJoinFailureIsNotWrappedAgain [
	"§10.8: the failure the scope's join delivered escapes as itself, not as a body failure
	carrying a second copy of the aggregate."
	| failure |
	failure := [ TaskScope run: [ :scope | scope fork: [ 1 / 0 ]. scope join ] ]
		on: ScopeFailure
		do: [ :f | f return: f ].
	self assert: failure cause isNil.
	self assert: 1 equals: failure failures size
]

{ #category : #tests }
TaskScopeTest >> testAnUndeliveredFailureIsSignalledAtANormalExit [
	"§10.8 'Normal return | Failed': the exit signals the scope failure."
	| failure |
	failure := [ TaskScope run: [ :scope | scope fork: [ 1 / 0 ]. #normal ] ]
		on: ScopeFailure
		do: [ :f | f return: f ].
	self assert: failure class == ScopeFailure.
	self assert: 1 equals: failure failures size
]

{ #category : #tests }
TaskScopeTest >> testNotificationsPassTheBoundary [
	"E.6 (corpus choice): resumable exceptions that are not errors keep their ordinary
	semantics across the boundary."
	self assert: 42 equals: ([ TaskScope run: [ :scope | (Notification signal: 'ask') + 1 ] ]
		on: Notification
		do: [ :n | n resume: 41 ]).
	self assert: (TaskScope run: [ :scope | Notification signal ]) isNil
]

{ #category : #tests }
TaskScopeTest >> testANonLocalReturnTakesEffectAfterTheExit [
	"§10.8: a valid non-local return completes once the scope settled."
	self assert: #early equals: (self returnEarlyFrom: #early)
]

{ #category : #tests }
TaskScopeTest >> testControlAfterExitSignalsScopeStateError [
	"§10.9: after exit, fork: and join signal ScopeStateError; the state reads #exited."
	| scope |
	scope := TaskScope run: [ :s | s ].
	self assert: #exited equals: scope state.
	self assert: scope isSettled.
	self should: [ scope fork: [ 1 ] ] raise: ScopeStateError.
	self should: [ scope join ] raise: ScopeStateError
]

{ #category : #tests }
TaskScopeTest >> testAJoinClosesTheScopeToFurtherForks [
	"§10.2: a fork after the first join fails before acceptance."
	TaskScope run: [ :scope |
		scope fork: [ 1 ].
		scope join.
		self should: [ scope fork: [ 2 ] ] raise: ScopeStateError.
		self assert: #settled equals: scope state ]
]

{ #category : #tests }
TaskScopeTest >> testTheScopeNeverCrossesABoundary [
	"F-34.3-076's leg (§10.9, §8.11.2): the owner-bound scope is refused as a child's capture."
	TaskScope run: [ :scope |
		self should: [ scope fork: [ scope join ] ] raise: BoundaryViolation.
		self should: [ [ scope state ] future ] raise: BoundaryViolation.
		self assert: #open equals: scope state ]
]

{ #category : #tests }
TaskScopeTest >> testForkAllAnswersTheResultsInOrder [
	"§4.16.3: one acceptance of every block, the results by position."
	| values |
	values := TaskScope run: [ :scope |
		| results |
		results := scope forkAll: { [ 1 ]. [ 2 ]. [ 3 ] }.
		scope join.
		results collect: [ :r | r value ] ].
	self assert: #(1 2 3) asArray equals: values
]

{ #category : #tests }
TaskScopeTest >> testAForkBlockMayTakeItsChildAuthority [
	"E.1: a fork block takes its ChildAuthority; without a plan it holds no lease."
	| answer |
	answer := TaskScope run: [ :scope |
		| result |
		result := scope fork: [ :authority | authority allocations size + authority leases size ].
		scope join.
		result value ].
	self assert: 0 equals: answer
]

{ #category : #tests }
TaskScopeTest >> testABodyFailureAfterTheOwnersCancelIsSignalled [
	"§10.8's table, 'Failure B, any': the owner's cancellation of its scope hides no failure of
	the body. The scope failure's cause is the body's error; it names no child, for the
	cancelled one is no failure, and keeps the cancellation information (§8.9)."
	| failure |
	failure := [ TaskScope run: [ :scope |
			scope fork: [ 1 ].
			scope cancel.
			1 / 0 ] ]
		on: ScopeFailure
		do: [ :f | f return: f ].
	self assert: (failure cause isKindOf: ZeroDivide).
	self assert: failure failures isEmpty.
	self assert: failure cancellation notNil
]

{ #category : #tests }
TaskScopeTest >> testAnOwnerCancelledInTheBodyEndsWhateverItsScopeRecorded [
	"§10.8's table, 'Accepted cancellation, cancelled by its owner': the owner cancels its scope
	and is then cancelled itself, in the body. The exit settles the child and delivers the
	owner's own cancellation."
	| log task |
	log := SharedStorage size: 2 initial: nil.
	task := Task execute: [
		TaskScope run: [ :scope |
			scope fork: [ 1 ].
			scope cancel.
			log at: 1 put: #cancelledTheScope.
			[ true ] whileTrue: [ Processor yield ] ].
		log at: 2 put: #afterTheScope ].
	self waitFor: log at: 1.
	task cancel.
	self assert: task observation awaitOutcome isCancelled.
	self assert: (log at: 2) isNil
]

{ #category : #tests }
TaskScopeTest >> testTheOwnerInspectsTheConditionAndTheRecordedOutcome [
	"§10.9: whether the scope carries the scope-cancellation condition, and its recorded outcome,
	before the scope settles, after it and after its exit. Asking delivers nothing (§10.7): the
	failure is still signalled by the exit."
	| var theScope failure |
	TaskScope run: [ :scope |
		theScope := scope.
		scope fork: [ 1 ].
		self deny: scope isCancelled.
		self assert: scope recordedOutcome isNil.
		scope join.
		self deny: scope isCancelled.
		self assert: #successful equals: scope recordedOutcome ].
	self deny: theScope isCancelled.
	self assert: #successful equals: theScope recordedOutcome.
	failure := [ TaskScope run: [ :scope |
			theScope := scope.
			(scope fork: [ 1 / 0 ]) outcome.
			self assert: scope isCancelled.
			self assert: scope recordedOutcome isNil ] ]
		on: ScopeFailure
		do: [ :f | f return: f ].
	self assert: 1 equals: failure failures size.
	self assert: theScope isCancelled.
	self assert: #failed equals: theScope recordedOutcome
]

{ #category : #tests }
TaskScopeTest >> testTheOwnersCancellationReachesTheChildrenFirst [
	"F-34.3-012's shape (§8.6, §10.7, E.5): the owner's task cancelled while its scope joins:
	the join accepts the cancellation, the child is cancelled and its cleanup runs before the
	owner's outcome is established."
	| log task outcome |
	log := SharedStorage size: 2 initial: nil.
	task := Task execute: [
		TaskScope run: [ :scope |
			scope fork: [
				[ log at: 2 put: #started. Checkpoint await: #neverArrivesForTheChild ]
					ensure: [ log at: 1 put: #childCleanedUp ] ].
			scope join ] ].
	self waitFor: log at: 2.
	task cancel.
	outcome := task observation awaitOutcome.
	self assert: outcome isCancelled.
	self assert: #childCleanedUp equals: (log at: 1)
]

{ #category : #tests }
TaskScopeTest >> testAJoinInsideACleanupLeavesTheRequestPending [
	<conforms: 'F-34.3-682'>
	"E.5, §8.4: a scope that a cleanup of the owner's cancellation opens has no request of its own;
	the join, which began masked, accepts none. The scope's child finishes, the join answers, and
	the owner ends as cancelled after the cleanup."
	| log task outcome |
	log := SharedStorage size: 2 initial: nil.
	task := Task execute: [
		[ log at: 2 put: #waiting. Checkpoint await: #neverArrivesForTheOwner ]
			ensure: [
				TaskScope run: [ :scope |
					| child |
					child := scope fork: [
						3 timesRepeat: [ Processor yield ].
						Processor checkCancellation.
						#finished ].
					log at: 1 put: (scope join == scope ifTrue: [ child value ] ifFalse: [ #otherAnswer ]) ] ] ].
	self waitFor: log at: 2.
	task cancel.
	outcome := task observation awaitOutcome.
	self assert: outcome isCancelled.
	self assert: #finished equals: (log at: 1)
]

{ #category : #tests }
TaskScopeTest >> testChildrenStartFromTheInheritableBindings [
	"E.9, §6.2, §10.4: the scope snapshots its owner's bindings; a binding whose value may cross
	is inherited, another shows its default."
	| binding var answer |
	binding := StructuredTestFixture binding.
	answer := binding value: 42 during: [
		TaskScope run: [ :scope |
			| plain private |
			plain := scope fork: [ StructuredTestFixture binding value ].
			private := binding value: OrderedCollection new during: [
				scope fork: [ StructuredTestFixture binding value ] ].
			scope join.
			{ plain value. private value } ] ].
	self assert: #(42 42) asArray equals: answer.
	answer := binding value: OrderedCollection new during: [
		TaskScope run: [ :scope |
			| result |
			result := scope fork: [ StructuredTestFixture binding value ].
			scope join.
			result value ] ].
	self assert: #unbound equals: answer
]

{ #category : #tests }
TaskScopeTest >> testIndependentChildrenTakeTheSameSnapshot [
	"E.9 closes M2's gap: an independent child starts from its creator's inheritable bindings."
	| binding |
	binding := StructuredTestFixture binding.
	self assert: 7 equals: (binding value: 7 during: [ [ StructuredTestFixture binding value ] future value ]).
	self assert: #unbound equals: (binding value: OrderedCollection new during: [
		[ StructuredTestFixture binding value ] future value ])
]

{ #category : #tests }
TaskScopeTest >> testTheDiagnosticsListTheLiveScope [
	"ADR-018 K: RuntimeDiagnostics scopes lists the live structured operations."
	| rows |
	rows := TaskScope run: [ :scope | RuntimeDiagnostics scopes ].
	self assert: (rows anySatisfy: [ :row | (row at: 1) == #scope and: [ (row at: 2) == #open ] ]).
	self deny: (RuntimeDiagnostics scopes anySatisfy: [ :row | (row at: 1) == #scope and: [ (row at: 2) == #open ] ])
]

{ #category : #tests }
TaskScopeTest >> testARefusedForkEstablishesNothing [
	"Row 1 of §27.6.10, C-6-011's shape (Companion §4.2): a fork refused before acceptance is no
	child; the earlier child runs on and the scope stays open."
	| answer |
	self requireFaultInjection.
	answer := TaskScope run: [ :scope |
		| first |
		first := scope fork: [ 1 ].
		self failAt: #beforeCompoundAcceptance class: #admission operation: #scopeFork during: [
			[ scope fork: [ 2 ] ] on: ResourceExhausted do: [ :e | e return: nil ] ].
		self assert: #open equals: scope state.
		scope fork: [ 3 ].
		scope join.
		first value ].
	self assert: 1 equals: answer
]

{ #category : #tests }
TaskScopeTest >> testAnAcceptedForkThatCannotStartFailsMinimally [
	"Row 2 of §27.6.10 (§27.6.7): an accepted fork that cannot begin settles with a minimal
	failure, part of the scope's arbitration, which the join delivers as a #minimal
	FailureDescription naming its reason and origin (§27.6.4)."
	| failure |
	self requireFaultInjection.
	failure := TaskScope run: [ :scope |
		self failAt: #afterChildAcceptance class: #application operation: #scopeFork during: [
			scope fork: [ 1 ] ].
		[ scope join. nil ] on: ScopeFailure do: [ :f | f return: f ] ].
	self assert: 1 equals: failure failures size.
	self assert: failure failures first isMinimal.
	self assert: #applicationExhaustion equals: failure failures first reason.
	self assert: failure failures first origin isInteger
]

{ #category : #tests }
TaskScopeTest >> testAnAggregateThatCannotBeBuiltIsDeliveredTruncated [
	"Row 7 of §27.6.10 (D.5): the preallocated minimal failure stands in, explicitly truncated,
	failure over cancellation; every later delivery signals it again."
	| pair |
	self requireFaultInjection.
	pair := TaskScope run: [ :scope |
		| var first second |
		scope fork: [ 1 / 0 ].
		self failAt: #duringAggregateConstruction class: #reporting operation: #aggregateBuild during: [
			first := [ scope join. nil ] on: ScopeFailure do: [ :f | f return: f ] ].
		second := [ scope join. nil ] on: ScopeFailure do: [ :f | f return: f ].
		{ first. second } ].
	self assert: pair first isTruncated.
	self assert: pair first == pair last.
	self assert: pair first failures isEmpty.
	self assert: 1 equals: pair first omitted.
	self assert: pair first cancellation isNil
]
