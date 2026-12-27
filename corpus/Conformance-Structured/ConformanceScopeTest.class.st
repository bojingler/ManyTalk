"Task scopes (spec §8.6, §8.9–8.10, §10; Companion §4.2; ADR-018 E): the structured-outcome rows
of §34.3 that a TaskScope carries.

- F-34.3-012 ('mandatory settlement under cancellation'), one method per order: the owner — a
  Task the test cancels — forks two children, the second under an exclusive borrow of a
  subregion the owner created, and is cancelled while both run in its body
  (cancelOwnerWhileChildrenRun) or while it waits in join (cancelOwnerWhileJoining, held first at
  #scopeJoinParked). Either way the children are cancelled, their ensure: blocks run and the
  borrow returns before the owner's own outcome, a cancellation, is delivered.
- F-34.3-071 ('established child failure taking precedence over enclosing cancellation', order
  failureThenOwnerCancelled): a child's failure is established — the scope has cancelled the
  other child, which the script holds in its cleanup — and then the owner, parked in join, is
  cancelled: the scope's failure is selected and incorporates the cancellation. The owner accepted
  it, so its handler is not asked and it ends as that failure (§8.9).
- F-34.3-072 ('failure arising during cancellation settlement taking precedence over
  cancellation-only completion', order cleanupFailsAfterCancellation): the owner is cancelled in
  join; the child it cancels fails in its ensure: block; the owner ends as that failure, not as
  cancelled (F-34.3-424: its handler for the scope's failure does not run, its cleanup does).
- F-34.3-426, and F-34.3-425 in part (the specification of 2026-12-24): a cancellation that the
  owner accepted in the scope's body, not in the join, keeps the handler from running as well; where
  none was accepted the same handler runs, and the owner goes on (§8.9).
- F-34.3-073 to F-34.3-075: a caught join failure is not signalled again at exit, repeated joins
  re-observe one recorded outcome — a fresh ScopeFailure each time over the identical failures
  Array, the children run once —, and a new body failure after a caught join failure is a
  ScopeFailure whose cause is that error and which repeats no child failure (§10.7, §10.8).
- F-34.3-076 ('unauthorized scope operations by a child failing before observation or effect'):
  the scope and its results cross no boundary; a child that reads the scope out of storage the
  owner lent it gets OwnershipError from fork:, join, cancel, keepSettled, nextSettled, state,
  isCancelled and recordedOutcome (§10.9).
- F-34.3-193 ('observing a cancelled future; observing a scope handle before join', from the
  specification's revision of 2026-10-19): a cancelled future answers its cancellation as data
  and signals ProducerCancelled in whoever asks for its value, which fails and is not cancelled
  (§9.3 as revised the same day); a scoped result read before the join waits for its fork and
  answers (§10.3 as revised).
- F-34.3-210 to F-34.3-212 (that revision, ADR-018 E.7 as amended): a result read before the join
  while a sibling still runs, the scope open to a further fork over the value read; a result
  request waiting for its fork as a cancellation point, the owner's cancellation settling the
  scope before its delivery; a later sibling failure failing the scope after an early read,
  which the owner's store keeps.
- F-34.3-411, F-34.3-422 and F-34.3-423: a fork into an open scope whose sibling has failed is
  accepted, never signals on that account, and its body does not begin (§10.5, §8.2); the race
  between the two in either order.
- F-34.3-412 to F-34.3-418, F-34.3-420 and F-34.3-421: the owner cancels its own scope (cancel,
  §10.5) and goes on: without children, after its only child succeeded, with the first result
  while a sibling waits, leaving without a join, its handlers and restarts in force; what is not
  contained, a failing cleanup and the owner's own cancellation; a fork after it, and a cancel
  after the scope has settled.
- F-34.3-425: the owner's failure handler runs and the owner continues, whether a failure or the
  owner's cancel cancelled the children.
- F-34.3-197 ('actor termination with pending transfers and children holding borrows of actor
  storage', same revision): closing a ConformanceStructuredActor whose turn lends actor storage
  to a child and waits for a pending transfer settles the child and returns the borrow before
  the actor terminates, abandons the transfer, and cancels its producer without waiting for it.

Written by WS-D4 (round 1) as skeletons; every test runs since WS-F3.6 (ADR-018 N)."
Class {
	#name : #ConformanceScopeTest,
	#superclass : #ConformanceStructuredCase,
	#category : 'Conformance-Structured'
}

{ #category : #support }
ConformanceScopeTest >> assert: anOutcome endedAsAScopeFailureOf: aString [
	"The outcome of an owner whose own cancellation had been accepted (§8.9): the scope's failure,
	which contains the failure of the one child that failed with aString and retains the
	cancellation."
	| failure |
	self assert: anOutcome isFailed.
	failure := anOutcome failureDescription.
	self assert: #ScopeFailure equals: failure className.
	self assert: aString equals: failure causes first messageText.
	self assert: failure retainsCancellation
]

{ #category : #support }
ConformanceScopeTest >> ownerOfTwoChildrenLoggingInto: aLog joining: aBoolean [
	"A Task named owner012 that runs a scope with two children: child012a, and child012b under
	an exclusive borrow of a subregion the owner creates, holding an Array whose slot 1 the child
	writes. Both log when they start (and reach a checkpoint of that name); then child012a parks
	and child012b yields, until they are cancelled, logging their cleanup — each into a log of
	its own, since the two run at once and an append is not atomic (see the class comment). The
	owner reaches #ownerForked, then joins when aBoolean is true and yields until it is cancelled
	otherwise. Its cleanup, which runs once TaskScope run: has exited, appends to aLog the entries
	the children had logged by then (child012a's, then child012b's), then #ownerExit, whether each
	child ended cancelled, the live leases the ledger counts, the fault of a write into the
	borrowed slot and that slot's contents."
	| logA logB |
	logA := self newLog.
	logB := self newLog.
	^ Task execute: [
		| region buffer footprint var first var second |
		Processor activeProcess name: 'owner012'.
		region := OwnedRegion create.
		buffer := region allocateDuring: [ Array new: 1 ].
		footprint := region registerSubregionContaining: (Array with: buffer).
		[ TaskScope run: [ :scope |
			first := scope fork: [
				Processor activeProcess name: 'child012a'.
				[ ConformanceStructuredCase logEntry: #childAStarted in: logA.
				  Checkpoint reach: #childAStarted.
				  Checkpoint await: #neverArrivesInConformanceScopeTest ]
					ensure: [ ConformanceStructuredCase logEntry: #childACleanup in: logA ] ].
			second := scope
				fork: [
					Processor activeProcess name: 'child012b'.
					[ buffer at: 1 put: #writtenUnderTheBorrow.
					  ConformanceStructuredCase logEntry: #childBStarted in: logB.
					  Checkpoint reach: #childBStarted.
					  ConformanceStructuredCase spinUntilCancelled ]
						ensure: [ ConformanceStructuredCase logEntry: #childBCleanup in: logB ] ]
				under: (BorrowRequest exclusive: footprint).
			Checkpoint reach: #ownerForked.
			aBoolean
				ifTrue: [ scope join ]
				ifFalse: [ ConformanceStructuredCase spinUntilCancelled ] ] ]
			ensure: [
				{ logA. logB } do: [ :childLog |
					1 to: (childLog at: 1) do: [ :i |
						ConformanceStructuredCase logEntry: (childLog at: i + 1) in: aLog ] ].
				ConformanceStructuredCase logEntry: #ownerExit in: aLog.
				ConformanceStructuredCase logEntry: first outcome isCancelled in: aLog.
				ConformanceStructuredCase logEntry: second outcome isCancelled in: aLog.
				ConformanceStructuredCase logEntry: (RuntimeDiagnostics ledgerCounts at: 11) in: aLog.
				ConformanceStructuredCase logEntry: (ConformanceStructuredCase faultOf: [ buffer at: 1 put: #ownerWritesAgain ]) in: aLog.
				ConformanceStructuredCase logEntry: (buffer at: 1) in: aLog ] ]
]

{ #category : #support }
ConformanceScopeTest >> assertSettledBeforeTheOwner: aLog leases: aCount [
	"Both children's cleanups ran before the owner's cleanup, which found both children
	cancelled, the leases back at aCount, the borrowed slot writable by the owner again."
	| entries exit |
	entries := self entriesOf: aLog.
	exit := entries indexOf: #ownerExit.
	self assert: exit > 0.
	self assert: (entries indexOf: #childACleanup) between: 1 and: exit - 1.
	self assert: (entries indexOf: #childBCleanup) between: 1 and: exit - 1.
	self assert: { true. true. aCount. #ok. #ownerWritesAgain } equals: (entries copyFrom: exit + 1 to: entries size)
]

{ #category : #support }
ConformanceScopeTest >> assert: anInteger between: low and: high [
	self assert: (anInteger >= low and: [ anInteger <= high ])
]

{ #category : #tests }
ConformanceScopeTest >> testOwnerCancelledWhileChildrenRunSettlesThemFirst [
	<conforms: 'F-34.3-012'>
	| log before script var owner |
	"§34.3 'mandatory settlement under cancellation' (§8.6: structured scopes propagate enclosing
	cancellation to unfinished children; §10.2: the scope cannot return or release borrowed
	authority while owned children can still execute or access it; §10.8, accepted body
	cancellation; §4.16.2; ADR-018 E.4, E.6, D.3), order cancelOwnerWhileChildrenRun: the script
	lets the test cancel the owner only once both children run — the borrower has written its
	slot — and the owner has forked them. The owner accepts the cancellation in its body; its scope
	exit closes the scope, cancels both children, waits until they have settled — their ensure:
	blocks ran, the borrow returned — and only then delivers the cancellation: the owner's cleanup,
	which runs after TaskScope run: has exited, finds both cleanups logged before it, both
	children cancelled, no lease beyond the test's baseline and the borrowed slot the owner's
	again. The owner's outcome is a cancellation."
	log := self newLog.
	before := self liveLeasesOf: self ledgerFootprint.
	script := ScheduleScript named: #cancelOwnerWhileChildrenRun.
	script checkpoint: #childAStarted for: 'child012a'.
	script checkpoint: #childBStarted for: 'child012b'.
	script checkpoint: #ownerForked for: 'owner012'.
	script checkpoint: #childrenRunning.
	script order: #childAStarted before: #childrenRunning.
	script order: #childBStarted before: #childrenRunning.
	script order: #ownerForked before: #childrenRunning.
	self runSchedule: script during: [
		owner := self ownerOfTwoChildrenLoggingInto: log joining: false.
		Checkpoint reach: #childrenRunning.
		owner cancel.
		self settle: owner observation ].
	self assert: owner observation isCancelled.
	self assert: ((self entriesOf: log) includes: #childAStarted).
	self assert: ((self entriesOf: log) includes: #childBStarted).
	self assertSettledBeforeTheOwner: log leases: before
]

{ #category : #tests }
ConformanceScopeTest >> testOwnerCancelledWhileJoiningSettlesTheChildrenFirst [
	<conforms: 'F-34.3-012'>
	| log before script var owner |
	"§34.3 'mandatory settlement under cancellation' (§10.7: waiting during join is a cancellation
	point, and cancellation accepted while joining does not abandon the join — the scope first
	completes mandatory settlement, then applies §8.9; ADR-018 E.5, I), order
	cancelOwnerWhileJoining: both children run and the owner has arrived at #scopeJoinParked and
	parked in join (a #scope wait) when the test cancels it. The join accepts the cancellation,
	propagates it to both children and keeps waiting until they have settled — cleanups run, the
	borrow returned — then delivers the cancellation, outcome-mediated (§8.8): the owner's
	cleanup finds the children settled before it, and the owner's outcome is a cancellation."
	log := self newLog.
	before := self liveLeasesOf: self ledgerFootprint.
	script := ScheduleScript named: #cancelOwnerWhileJoining.
	script checkpoint: #childAStarted for: 'child012a'.
	script checkpoint: #childBStarted for: 'child012b'.
	script checkpoint: #scopeJoinParked for: 'owner012' occurrence: 1.
	script checkpoint: #ownerJoining.
	script order: #childAStarted before: #ownerJoining.
	script order: #childBStarted before: #ownerJoining.
	script order: #scopeJoinParked before: #ownerJoining.
	self runSchedule: script during: [
		owner := self ownerOfTwoChildrenLoggingInto: log joining: true.
		Checkpoint reach: #ownerJoining.
		self waitUntil: [ self isProcessNamed: 'owner012' waitingOn: #scope ].
		owner cancel.
		self settle: owner observation ].
	self assert: owner observation isCancelled.
	self assertSettledBeforeTheOwner: log leases: before
]

{ #category : #tests }
ConformanceScopeTest >> testFailureEstablishedBeforeTheOwnersCancellationIsDelivered [
	<conforms: 'F-34.3-071'>
	| log started script var owner |
	"§34.3 'established child failure taking precedence over enclosing cancellation' (§8.9 F with
	or without C: failure, the failure representation retaining the cancellation information, and
	an acceptance that no selected outcome undoes; §10.5, §10.7; ADR-018 E.4–E.5), order
	failureThenOwnerCancelled: the failer's failure is established, so the scope cancels the
	sleeper, which the script holds in its cleanup at #sleeperCleanup; with the owner parked in
	join, the test cancels it and only then releases the sleeper. The join accepted the
	cancellation and kept waiting; after the sleeper settled the ScopeFailure — the failer's one
	failure, the cancellation incorporated — takes the cancelled outcome's place: the owner's
	handler is not asked, its cleanup runs, and its task ends as that failure. The failer fails once
	the sleeper runs inside its protected block (the flag started): a sleeper the scope cancelled
	at its first send would never have armed its cleanup."
	log := self newLog.
	started := self newFlag.
	script := ScheduleScript named: #failureThenOwnerCancelled.
	script checkpoint: #sleeperCleanup for: 'sleeper071'.
	script checkpoint: #ownerCancelled.
	script order: #ownerCancelled before: #sleeperCleanup.
	self runSchedule: script during: [
		owner := Task execute: [
			Processor activeProcess name: 'owner071'.
			TaskScope run: [ :scope |
				scope fork: [
					Processor activeProcess name: 'failer071'.
					ConformanceStructuredCase waitForFlag: started.
					Error signal: 'the established failure' ].
				scope fork: [
					Processor activeProcess name: 'sleeper071'.
					[ started at: 1 put: 1.
					  ConformanceStructuredCase spinUntilCancelled ]
						ensure: [
							ConformanceStructuredCase logEntry: #sleeperCancelled in: log.
							Checkpoint reach: #sleeperCleanup ] ].
				[ [ scope join. ConformanceStructuredCase logEntry: #joinSucceeded in: log ]
					ensure: [ ConformanceStructuredCase logEntry: #ownerCleanup in: log ] ]
					on: ScopeFailure
					do: [ :failure |
						ConformanceStructuredCase logEntry: #scopeFailure in: log.
						failure return: nil ].
				ConformanceStructuredCase logEntry: #ownerContinued in: log.
				#scopeDone ] ].
		Checkpoint await: #sleeperCleanup.
		self waitUntil: [ self isProcessNamed: 'owner071' waitingOn: #scope ].
		owner cancel.
		Checkpoint reach: #ownerCancelled.
		self settle: owner observation ].
	self assert: #(#sleeperCancelled #ownerCleanup) asArray equals: (self entriesOf: log).
	self assert: owner observation awaitOutcome endedAsAScopeFailureOf: 'the established failure'
]

{ #category : #tests }
ConformanceScopeTest >> testCleanupFailingDuringCancellationSettlementIsDelivered [
	<conforms: 'F-34.3-072'>
	<conforms: 'F-34.3-424'>
	| log script var owner |
	"§34.3 'failure arising during cancellation settlement taking precedence over cancellation-only
	completion' (§8.9: an established failure discovered during required settlement replaces the
	outgoing cancellation outcome, and an exception escaping cleanup is a reportable failure;
	§10.5, §10.7; ADR-018 E.4–E.5), order cleanupFailsAfterCancellation: the child runs and the
	owner has parked in join when the test cancels the owner. The join accepts the cancellation
	and propagates it; the child's ensure: block signals an Error while the cancellation unwinds
	it, so the child fails. The scope's failure — the child's one failure, the cancellation
	incorporated — is selected rather than cancellation. The owner's own cancellation was accepted,
	so its handler does not run; its cleanup blocks run once each, and it ends as that failure,
	neither as cancelled nor successfully (§8.9)."
	log := self newLog.
	script := ScheduleScript named: #cleanupFailsAfterCancellation.
	script checkpoint: #childStarted for: 'child072'.
	script checkpoint: #scopeJoinParked for: 'owner072' occurrence: 1.
	script checkpoint: #ownerJoining.
	script order: #childStarted before: #ownerJoining.
	script order: #scopeJoinParked before: #ownerJoining.
	self runSchedule: script during: [
		owner := Task execute: [
			Processor activeProcess name: 'owner072'.
			TaskScope run: [ :scope |
				scope fork: [
					Processor activeProcess name: 'child072'.
					[ Checkpoint reach: #childStarted.
					  ConformanceStructuredCase spinUntilCancelled ]
						ensure: [
							ConformanceStructuredCase logEntry: #cleanupStarted in: log.
							Error signal: 'the cleanup fails' ] ].
				[ [ [ scope join. ConformanceStructuredCase logEntry: #joinSucceeded in: log ]
					ensure: [ ConformanceStructuredCase logEntry: #innerCleanup in: log ] ]
					on: ScopeFailure
					do: [ :failure |
						ConformanceStructuredCase logEntry: #scopeFailure in: log.
						failure return: nil ] ]
					ensure: [ ConformanceStructuredCase logEntry: #outerCleanup in: log ].
				ConformanceStructuredCase logEntry: #ownerContinued in: log.
				#scopeDone ] ].
		Checkpoint reach: #ownerJoining.
		self waitUntil: [ self isProcessNamed: 'owner072' waitingOn: #scope ].
		owner cancel.
		self settle: owner observation ].
	self assert: #(#cleanupStarted #innerCleanup #outerCleanup) asArray equals: (self entriesOf: log).
	self assert: owner observation awaitOutcome endedAsAScopeFailureOf: 'the cleanup fails'
]

{ #category : #tests }
ConformanceScopeTest >> testAScopeFailureIsHandledWhereTheOwnerWasNotCancelled [
	| log owner |
	"Part of F-34.3-425 (§8.9, first column): one child fails, which cancels its sibling. No
	cancellation of the owner has been accepted, so its handler runs, and the owner goes on, nothing
	delivered to it at a later cancellation point. The row's other half, the owner cancelling the
	scope itself, waits for that operation (§10.5), and the ID with it."
	log := self newLog.
	owner := Task execute: [
		TaskScope run: [ :scope | | sibling |
			sibling := scope fork: [ ConformanceStructuredCase spinUntilCancelled ].
			scope fork: [ Error signal: 'one child' ].
			[ scope join ]
				on: ScopeFailure
				do: [ :failure |
					ConformanceStructuredCase logEntry: failure failures size in: log.
					ConformanceStructuredCase logEntry: failure failures first messageText in: log.
					failure return: nil ].
			ConformanceStructuredCase logEntry: sibling outcome isCancelled in: log ].
		Processor checkCancellation.
		#wentOn ].
	self assert: #wentOn equals: (self settle: owner observation) value.
	self assert: #(1 'one child' true) asArray equals: (self entriesOf: log)
]

{ #category : #tests }
ConformanceScopeTest >> testAScopeFailureFoundAtExitByACancelledOwner [
	<conforms: 'F-34.3-426'>
	| log owner |
	"§8.9: the child has failed and nobody has observed it when the owner's cancellation is accepted
	in the scope's body. The exit finds the failure and selects it; the handler outside the scope,
	established before the acceptance, does not run, and the owner ends as that failure."
	log := self newLog.
	owner := Task execute: [
		[ TaskScope run: [ :scope | | child |
			child := scope fork: [ Error signal: 'undelivered' ].
			[ child isSettled ] whileFalse: [ Processor yield ].
			ConformanceStructuredCase logEntry: #childSettled in: log.
			ConformanceStructuredCase spinUntilCancelled ] ]
			on: ScopeFailure
			do: [ :failure |
				ConformanceStructuredCase logEntry: #scopeFailure in: log.
				failure return: nil ] ].
	self waitUntil: [ (self entriesOf: log) includes: #childSettled ].
	owner cancel.
	self settle: owner observation.
	self assert: #(#childSettled) asArray equals: (self entriesOf: log).
	self assert: owner observation awaitOutcome endedAsAScopeFailureOf: 'undelivered'
]

{ #category : #tests }
ConformanceScopeTest >> testCaughtJoinFailureIsNotSignalledAgainAtExit [
	<conforms: 'F-34.3-073'>
	| var theScope answer |
	"§34.3 'caught explicit scope-join failure not being reported again at implicit exit' (§10.7: a
	join marks its recorded outcome delivered when it signals failure; §10.8: implicit exit
	observes the outcome only if no join delivered it, so catching a failure from an explicit join
	does not cause the same child failures to be signalled again; ADR-018 E.5–E.6): the body
	catches the join's ScopeFailure and answers #caught; TaskScope run: answers #caught and
	signals nothing, the scope has exited, and a join after exit is a ScopeStateError."
	answer := [ TaskScope run: [ :scope |
			theScope := scope.
			scope fork: [ Error signal: 'the child fails' ].
			[ scope join. #joined ] on: ScopeFailure do: [ :failure | failure return: #caught ] ] ]
		on: ScopeFailure
		do: [ :failure | failure return: #signalledAgainAtExit ].
	self assert: #caught equals: answer.
	self assert: #exited equals: theScope state.
	self should: [ theScope join ] raise: ScopeStateError.
	self should: [ theScope cancel ] raise: ScopeStateError.
	self should: [ theScope fork: [ 1 ] ] raise: ScopeStateError
]

{ #category : #tests }
ConformanceScopeTest >> testRepeatedJoinsReobserveTheRecordedOutcome [
	<conforms: 'F-34.3-074'>
	| log |
	"§34.3 'repeated explicit joins re-observing the cached settlement outcome' (§10.7: repeated
	joins do not restart children, repeat cleanup or authority return or recompute aggregation;
	they observe the same recorded child outcomes and failure ordering; the corpus chooses fresh
	delivery wrappers; ADR-018 E.5, D.5): two children fail — which of them failed may vary with
	the schedule, the second being cancelled when the first failure is established first. Three
	joins deliver three distinct ScopeFailures over the identical failures Array and equal
	positions, ascending; each child ran at most once, and nothing ran again."
	log := self newLog.
	TaskScope run: [ :scope | | first second third entries |
		scope fork: [ ConformanceStructuredCase logEntry: #childOneRan in: log. Error signal: 'child one fails' ].
		scope fork: [ ConformanceStructuredCase logEntry: #childTwoRan in: log. Error signal: 'child two fails' ].
		first := [ scope join. nil ] on: ScopeFailure do: [ :failure | failure return: failure ].
		entries := self entriesOf: log.
		second := [ scope join. nil ] on: ScopeFailure do: [ :failure | failure return: failure ].
		third := [ scope join. nil ] on: ScopeFailure do: [ :failure | failure return: failure ].
		self assert: (first isKindOf: ScopeFailure).
		self assert: (third isKindOf: ScopeFailure).
		self deny: first == second.
		self deny: second == third.
		self assert: first failures notEmpty.
		self assert: first failures == second failures.
		self assert: second failures == third failures.
		self assert: first positions asArray equals: third positions asArray.
		self assert: first positions asArray equals: first positions asArray sorted.
		self assert: first failures size equals: first positions size.
		self assert: entries equals: (self entriesOf: log).
		self assert: entries size equals: entries asSet size ]
]

{ #category : #tests }
ConformanceScopeTest >> testNewBodyFailureAfterACaughtJoinFailureRepeatsNoChildFailure [
	<conforms: 'F-34.3-075'>
	| failure |
	"§34.3 'a new body failure after a caught join failure without duplicate child-failure entries'
	(§10.8: if the body catches a join failure and subsequently raises a different failure, that
	new failure is reportable, and previously delivered child failures are not added again; ADR-018
	E.6): after the body caught the join's ScopeFailure, it divides by zero. The ZeroDivide does
	not cross the scope boundary — the handler outside TaskScope run: never sees it —; what
	arrives is a ScopeFailure whose cause is that ZeroDivide and which carries no child failure
	and no operation failure."
	failure := [ [ TaskScope run: [ :scope |
				scope fork: [ Error signal: 'the child fails' ].
				[ scope join ] on: ScopeFailure do: [ :caught | caught return: nil ].
				1 / 0.
				#unreachable ] ]
			on: ZeroDivide
			do: [ :escaped | escaped return: #zeroDivideCrossedTheBoundary ] ]
		on: ScopeFailure
		do: [ :signalled | signalled return: signalled ].
	self assert: (failure isKindOf: ScopeFailure).
	self assert: #scope equals: failure kind.
	self assert: (failure cause isKindOf: ZeroDivide).
	self assert: failure failures isEmpty.
	self assert: failure operationFailures isEmpty
]

{ #category : #tests }
ConformanceScopeTest >> testTheScopeAndItsResultsNeverCrossABoundary [
	<conforms: 'F-34.3-076'>
	| shared |
	"§34.3 'unauthorized scope operations by a child failing before observation or effect'
	(§10.9; §8.11.2: a task-scope handle is owner-bound; §7.5; ADR-018 A.2, E.8): a scope and its
	scoped results are owner-bound, so no boundary passes them: an independent future capturing
	either, a fork capturing either and a shared cell storing either are BoundaryViolation before
	any effect. The refused forks are no children (Companion §4.2): the scope stays open, its one
	child's result is answered after join, and the shared cell is unchanged."
	shared := SharedStorage size: 1 initial: nil.
	TaskScope run: [ :scope | | result |
		result := scope fork: [ 42 ].
		self should: [ [ scope state ] future ] raise: BoundaryViolation.
		self should: [ [ result outcome ] future ] raise: BoundaryViolation.
		self should: [ scope fork: [ scope state ] ] raise: BoundaryViolation.
		self should: [ scope fork: [ result value ] ] raise: BoundaryViolation.
		self should: [ shared at: 1 put: scope ] raise: BoundaryViolation.
		self should: [ shared at: 1 put: result ] raise: BoundaryViolation.
		self assert: #open equals: scope state.
		self assert: scope == scope join.
		self assert: 42 equals: result value ].
	self assert: (shared at: 1) isNil
]

{ #category : #tests }
ConformanceScopeTest >> testAChildReachingTheScopeThroughLentStorageIsRefused [
	<conforms: 'F-34.3-076'>
	| log region buffer footprint |
	"§34.3 'unauthorized scope operations by a child failing before observation or effect' (§10.9:
	a descendant does not acquire scope permissions by being a member or by retaining the scope
	reference, and an unauthorized operation signals OwnershipError before inspecting protected
	scope state or performing effects; ADR-018 E.8): the owner stores its scope in an Array of a
	region it created and lends the Array's subregion to its child exclusively. The child reads
	the scope out of the borrowed slot — reading it is what the borrow authorizes — and every
	control operation it tries, fork:, join, cancel, keepSettled, nextSettled, state, isCancelled and
	recordedOutcome, is OwnershipError; its cancel cancels nothing. Runtime propagation and
	settlement are not application calls: the owner's join answers the scope, settled with the
	one child it forked."
	log := self newLog.
	region := OwnedRegion create.
	buffer := region allocateDuring: [ Array new: 1 ].
	footprint := region registerSubregionContaining: (Array with: buffer).
	TaskScope run: [ :scope |
		buffer at: 1 put: scope.
		scope
			fork: [ | reached |
				reached := buffer at: 1.
				ConformanceStructuredCase logEntry: (ConformanceStructuredCase faultOf: [ reached fork: [ #intruder ] ]) in: log.
				ConformanceStructuredCase logEntry: (ConformanceStructuredCase faultOf: [ reached join ]) in: log.
				ConformanceStructuredCase logEntry: (ConformanceStructuredCase faultOf: [ reached cancel ]) in: log.
				ConformanceStructuredCase logEntry: (ConformanceStructuredCase faultOf: [ reached keepSettled ]) in: log.
				ConformanceStructuredCase logEntry: (ConformanceStructuredCase faultOf: [ reached nextSettled ]) in: log.
				ConformanceStructuredCase logEntry: (ConformanceStructuredCase faultOf: [ reached state ]) in: log.
				ConformanceStructuredCase logEntry: (ConformanceStructuredCase faultOf: [ reached isCancelled ]) in: log.
				ConformanceStructuredCase logEntry: (ConformanceStructuredCase faultOf: [ reached recordedOutcome ]) in: log.
				#done ]
			under: (BorrowRequest exclusive: footprint).
		self assert: scope == scope join.
		self assert: #successful equals: scope recordedOutcome.
		self assert: #settled equals: scope state ].
	self assert: 8 equals: (self entriesOf: log) size.
	self assert: ((self entriesOf: log) allSatisfy: [ :each | each == #OwnershipError ])
]

{ #category : #tests }
ConformanceScopeTest >> testACancelledFutureAndAResultBeforeTheJoinAreObservedAsSuch [
	<conforms: 'F-34.3-193'>
	| log task cancelled observer outcome |
	"§34.3 'observing a cancelled future; observing a scope handle before join' (the
	specification's revision of 2026-10-19). A cancelled future answers its cancellation as data
	to awaitOutcome (§9.8.3) and signals the cancelled-producer condition in whoever asks for its
	value (§9.3 as revised the same day): the observing task ends failed with ProducerCancelled —
	not cancelled: nobody cancelled it —, without reaching the statement after value, and its
	ensure: block runs. A scoped result read before the join answers its value and its outcome once its
	fork has settled — the request waits for that fork, not for the scope (§10.3 as revised by
	the Foundation revision of 2026-10-19; ADR-018 E.7 as amended) —, and answers both again
	after the join."
	log := self newLog.
	task := Task execute: [ ConformanceStructuredCase spinUntilCancelled ].
	task cancel.
	cancelled := self settle: task observation.
	self assert: cancelled awaitOutcome isCancelled.
	observer := Task execute: [
		[ cancelled value.
		  ConformanceStructuredCase logEntry: #afterTheValue in: log ]
			ensure: [ ConformanceStructuredCase logEntry: #observerUnwound in: log ] ].
	outcome := (self settle: observer observation) awaitOutcome.
	self assert: outcome isFailed.
	self deny: outcome isCancelled.
	self assert: #ProducerCancelled equals: outcome failureDescription className.
	self assert: #(#observerUnwound) asArray equals: (self entriesOf: log).
	TaskScope run: [ :scope |
		| result |
		result := scope fork: [ 7 ].
		self assert: 7 equals: result value.
		self assert: result outcome isSucceeded.
		self assert: result isSettled.
		scope join.
		self assert: 7 equals: result value.
		self assert: result outcome isSucceeded ]
]

{ #category : #tests }
ConformanceScopeTest >> testClosingAnActorSettlesItsBorrowersAndAbandonsItsPendingTransfer [
	<conforms: 'F-34.3-197'>
	| log lent release control actor before atTermination after |
	"§34.3 'actor termination with pending transfers and children holding borrows of actor
	storage' (the specification's revision of 2026-10-19; §15.7 step 6, §15.4, §10.7, §4.20.4,
	§4.20.1; ADR-018 H). A ConformanceStructuredActor's turn lends a range of a region the actor
	owns to a child and waits for a transfer still pending; closing the actor settles the child
	first — its cleanup still reads the borrowed slot —, returns the borrow, abandons the pending
	transfer when the turn's process terminates and only then terminates the actor; nothing after
	the join runs. The abandonment cancels the producer and does not wait for it: its cleanup block
	is still running when the actor has terminated. Released, the block ends, the endpoint record
	goes with its producer, and no unit was discarded, since none was built. Transfers sent to a
	closing actor in envelopes stay with their senders (C-6-009's ActorTest)."
	log := self newLog.
	lent := self newFlag.
	release := self newFlag.
	before := self ledgerFootprint.
	control := Actor spawn: ConformanceStructuredActor with: (ActorSpec build: [ :spec |
		spec name: 'closedWhileLending'; arguments: log ]).
	actor := control reference.
	actor send: #lendUntilClosed:releasing: with: lent with: release.
	self waitUntil: [ (lent at: 1) = 1 and: [ self isProcessNamed: 'closedWhileLending' waitingOn: #scope ] ].
	self assert: (self liveLeasesOf: self ledgerFootprint) equals: (self liveLeasesOf: before) + 1.
	self assert: (self pendingEndpointsOf: self ledgerFootprint) equals: (self pendingEndpointsOf: before) + 1.
	control close.
	self waitUntil: [ actor isTerminated ].
	atTermination := self ledgerFootprint.
	self assert: #(#lending #borrowed) asArray equals: (self entriesOf: log).
	self assert: (self liveLeasesOf: atTermination) equals: (self liveLeasesOf: before).
	self assert: (self pendingEndpointsOf: atTermination) equals: (self pendingEndpointsOf: before).
	self assert: (self abandonedEndpointsOf: atTermination) equals: (self abandonedEndpointsOf: before) + 1.
	release at: 1 put: 1.
	self waitUntil: [ (self endpointsOf: self ledgerFootprint) = (self endpointsOf: before) ].
	after := self ledgerFootprint.
	self assert: (self discardedUnitsOf: after) equals: (self discardedUnitsOf: before).
	self assert: (self abandonedEndpointsOf: after) equals: (self abandonedEndpointsOf: before)
]

{ #category : #tests }
ConformanceScopeTest >> testAResultIsObservedBeforeJoinWhileSiblingsRun [
	<conforms: 'F-34.3-210'>
	| log flag |
	"§34.3 'a child's result observed before join once that child has settled, while its siblings
	still run, with the scope remaining open to further forks' (the Foundation revision of
	2026-10-19); §10.2, §10.3; ADR-018 E.7 as amended. The owner forks a child that waits for a
	flag and one that answers at once, reads the second's result while the first still waits —
	the request waited for that fork alone —, forks a third child over the value it read and only
	then releases the first, whose value it awaits before the join. State and outcome tell what has
	settled without waiting; after the join the results are what they were."
	log := self newLog.
	flag := self newFlag.
	TaskScope run: [ :scope |
		| waiting quick answer later |
		waiting := scope fork: [ ConformanceStructuredCase waitForFlag: flag. #waited ].
		quick := scope fork: [ 6 * 7 ].
		answer := quick value.
		self log: answer in: log.
		self log: quick isSettled in: log.
		self log: quick state in: log.
		self log: quick outcome isSucceeded in: log.
		self log: waiting state in: log.
		later := scope fork: [ answer + 1 ].
		self log: later value in: log.
		self log: waiting isSettled in: log.
		flag at: 1 put: 1.
		self log: waiting value in: log.
		scope join.
		self log: quick value in: log.
		self log: quick outcome result in: log ].
	self
		assert: #(42 true #completed true #pending 43 false #waited 42 42) asArray
		equals: (self entriesOf: log)
]

{ #category : #tests }
ConformanceScopeTest >> testARequestWaitingForAForkIsACancellationPoint [
	<conforms: 'F-34.3-211'>
	| log ownerLog task outcome |
	"§34.3 'a result request waiting for an unsettled child, with owner cancellation accepted
	during the wait settling the scope before delivery' (the revision of 2026-10-19); §10.3,
	§10.8, §8.4; ADR-018 E.7 as amended. The owner — a Task — forks a child that runs until it is
	cancelled and asks for its value; parked on the fork (wait kind #future), it is cancelled. The
	cancellation is accepted at the wait, which requests the child's: the statement after value
	never runs, the cleanup blocks of the owner and of the child run, in either order or at once,
	and only when the scope has settled is the owner's cancellation delivered — the task ends
	cancelled, with both cleanups logged, each in the log of its process. The test cancels the owner
	only once the child has started, so that the child's ensure: is established (a fork cancelled
	before it starts runs no cleanup)."
	log := self newLog.
	ownerLog := self newLog.
	task := Task execute: [
		Processor activeProcess name: 'owner211'.
		TaskScope run: [ :scope |
			| child |
			child := scope fork: [
				[ ConformanceStructuredCase logEntry: #childStarted in: log.
				  ConformanceStructuredCase spinUntilCancelled ]
					ensure: [ ConformanceStructuredCase logEntry: #childCleanup in: log ] ].
			[ child value.
			  ConformanceStructuredCase logEntry: #afterValue in: ownerLog ]
				ensure: [ ConformanceStructuredCase logEntry: #ownerUnwound in: ownerLog ] ] ].
	self waitUntil: [
		((self entriesOf: log) includes: #childStarted)
			and: [ self isProcessNamed: 'owner211' waitingOn: #future ] ].
	task cancel.
	outcome := (self settle: task observation) awaitOutcome.
	self assert: outcome isCancelled.
	self deny: outcome isFailed.
	self assert: #(#childStarted #childCleanup) asArray equals: (self entriesOf: log).
	self assert: #(#ownerUnwound) asArray equals: (self entriesOf: ownerLog)
]

{ #category : #tests }
ConformanceScopeTest >> testALaterSiblingFailureFailsTheScopeAfterAnEarlyObservation [
	<conforms: 'F-34.3-212'>
	| log flag box |
	"§34.3 'a later sibling failure failing the scope after an earlier child's result was
	observed, without undoing what the owner did with that result' (the revision of 2026-10-19);
	§10.3, §10.5, §10.7; ADR-018 E.7 as amended. The owner reads one child's result and stores it
	in an Array of its own while a sibling still waits; released, the sibling fails. The join
	signals a ScopeFailure naming that failure alone, the owner's store stays, the first result
	still answers after the caught failure, and the failed sibling's result request is NoResult."
	log := self newLog.
	flag := self newFlag.
	box := Array new: 1.
	TaskScope run: [ :scope |
		| first second |
		first := scope fork: [ 10 ].
		second := scope fork: [ ConformanceStructuredCase waitForFlag: flag. 1 / 0 ].
		box at: 1 put: first value.
		flag at: 1 put: 1.
		[ scope join.
		  self log: #joined in: log ]
			on: ScopeFailure
			do: [ :failure |
				self log: failure failures size in: log.
				self log: failure failures first className in: log.
				failure return: nil ].
		self log: first value in: log.
		self log: (self class faultOf: [ second value ]) in: log ].
	self assert: #(1 #ZeroDivide 10 #NoResult) asArray equals: (self entriesOf: log).
	self assert: 10 equals: (box at: 1)
]

{ #category : #support }
ConformanceScopeTest >> firstResultLeavingBy: aSymbol log: aLog [
	"Take the first result of a scope of two children, cancel the scope and leave it without a
	join: by a non-local return when aSymbol is #nonLocalReturn, by the end of the body
	otherwise. The sibling waits at a cancellation point and logs its cleanup in aLog."
	^ TaskScope run: [ :scope |
		| first started result |
		started := self newFlag.
		first := scope fork: [ 6 * 7 ].
		scope fork: [
			[ started at: 1 put: 1.
			  Checkpoint await: #neverArrivesInConformanceScopeTest ]
				ensure: [ ConformanceStructuredCase logEntry: #siblingCleanup in: aLog ] ].
		result := first value.
		ConformanceStructuredCase waitForFlag: started.
		scope cancel.
		aSymbol == #nonLocalReturn ifTrue: [ ^ #returned -> result ].
		#ended -> result ]
]

{ #category : #support }
ConformanceScopeTest >> isScopeCancelledOfOwnerNamed: aString [
	"Whether the one live task scope of the process named aString carries the
	scope-cancellation condition (RuntimeDiagnostics scopes, §31)."
	| pid |
	pid := self class pidOfProcessNamed: aString.
	^ RuntimeDiagnostics scopes anySatisfy: [ :row |
		(row at: 1) == #scope and: [ (row at: 3) = pid and: [ row at: 6 ] ] ]
]

{ #category : #tests }
ConformanceScopeTest >> testAForkAfterASiblingsFailureIsAcceptedAndDoesNotBegin [
	<conforms: 'F-34.3-411'>
	| log ran region buffer footprint before |
	"§34.3 'a fork after a sibling's failure has been established in an open scope being
	accepted, its child settling as cancelled without running its body, and join signaling the
	scope failure' (§10.5; §8.2: the start of a child's body is a cancellation point; §10.2: the
	condition is separate from the state, an open scope that carries it stays open). The owner
	learns of the failure through the failed child's outcome. Every later fork is accepted: one
	whose body sends nothing, one that would log, both of a forkAll:, and one that borrows, whose
	grant has returned when it has settled. None of their bodies begins."
	log := self newLog.
	ran := self newLog.
	region := OwnedRegion create.
	buffer := region allocateDuring: [ Array new: 1 ].
	footprint := region registerSubregionContaining: (Array with: buffer).
	before := self liveLeasesOf: self ledgerFootprint.
	TaskScope run: [ :scope |
		| failed silent logging pair borrowing |
		failed := scope fork: [ Error signal: 'the first child fails' ].
		self log: failed outcome isFailed in: log.
		self log: scope isCancelled in: log.
		silent := scope fork: [ 42 ].
		logging := scope fork: [ ConformanceStructuredCase logEntry: #begun in: ran ].
		pair := scope forkAll: { [ 43 ]. [ ConformanceStructuredCase logEntry: #begun in: ran ] }.
		borrowing := scope
			fork: [ buffer at: 1 put: #written ]
			under: (BorrowRequest exclusive: footprint).
		self log: scope state in: log.
		{ silent. logging. pair first. pair last. borrowing } do: [ :each |
			self log: each outcome isCancelled in: log ].
		self log: (self class faultOf: [ silent value ]) in: log.
		self log: scope state in: log.
		[ scope join. self log: #joined in: log ]
			on: ScopeFailure
			do: [ :failure |
				self log: failure failures size in: log.
				self log: failure failures first messageText in: log.
				failure return: nil ].
		self log: scope recordedOutcome in: log ].
	self
		assert: #(true true #open true true true true true #NoResult #open 1 'the first child fails' #failed) asArray
		equals: (self entriesOf: log).
	self assert: (self entriesOf: ran) isEmpty.
	self assert: (buffer at: 1) isNil.
	self assert: before equals: (self liveLeasesOf: self ledgerFootprint)
]

{ #category : #tests }
ConformanceScopeTest >> testTheSameAfterTheOwnerHandledTheFailedChildsNoResult [
	<conforms: 'F-34.3-422'>
	| log ran |
	"§34.3 'the same outcome when the owner has first observed and handled the no-result
	condition of the failed child' (§10.3, §10.5): handling NoResult withdraws nothing. The scope
	stays open and carries the condition, later forks are accepted and do not begin — a body that
	sends nothing would otherwise complete —, and the join signals the scope failure."
	log := self newLog.
	ran := self newLog.
	TaskScope run: [ :scope |
		| failed answer silent later |
		failed := scope fork: [ 1 / 0 ].
		answer := [ failed value ] on: NoResult do: [ :noResult | noResult return: #handled ].
		self log: answer in: log.
		self log: scope state in: log.
		silent := scope fork: [ 42 ].
		later := scope fork: [ ConformanceStructuredCase logEntry: #begun in: ran ].
		self log: silent outcome isCancelled in: log.
		self log: later outcome isCancelled in: log.
		[ scope join. self log: #joined in: log ]
			on: ScopeFailure
			do: [ :failure |
				self log: failure failures size in: log.
				self log: failure failures first className in: log.
				failure return: nil ] ].
	self assert: #(#handled #open true true 1 #ZeroDivide) asArray equals: (self entriesOf: log).
	self assert: (self entriesOf: ran) isEmpty
]

{ #category : #tests }
ConformanceScopeTest >> testAForkIsAcceptedAfterASiblingsFailureWasEstablishedMeanwhile [
	<conforms: 'F-34.3-423'>
	| log script var owner |
	"§34.3 'a fork racing with the establishment of a sibling's failure being accepted in either
	order and never signaling on account of that failure' (§10.5), order failureThenAcceptance:
	the owner's second fork is held before its acceptance until the first child's failure is
	established. The fork answers its result all the same, its child does not begin — its body
	sends nothing and would complete —, and the join signals the one failure."
	log := self newLog.
	script := ScheduleScript named: #failureThenAcceptance.
	script checkpoint: #scopeForkBeforeAcceptance for: 'owner423a' occurrence: 2.
	script checkpoint: #failureEstablished.
	script order: #failureEstablished before: #scopeForkBeforeAcceptance.
	self runSchedule: script during: [
		owner := Task execute: [
			Processor activeProcess name: 'owner423a'.
			TaskScope run: [ :scope |
				| second |
				scope fork: [ 1 / 0 ].
				second := scope fork: [ 42 ].
				ConformanceStructuredCase logEntry: #forked in: log.
				ConformanceStructuredCase logEntry: second outcome isCancelled in: log.
				[ scope join ] on: ScopeFailure do: [ :failure |
					ConformanceStructuredCase logEntry: failure failures size in: log.
					failure return: nil ].
				#ownerContinued ] ].
		self waitUntil: [ self isScopeCancelledOfOwnerNamed: 'owner423a' ].
		Checkpoint reach: #failureEstablished.
		self settle: owner observation ].
	self assert: #ownerContinued equals: owner observation value.
	self assert: #(#forked true 1) asArray equals: (self entriesOf: log)
]

{ #category : #tests }
ConformanceScopeTest >> testAForkIsAcceptedBeforeASiblingsFailureIsEstablished [
	<conforms: 'F-34.3-423'>
	| log script var owner |
	"§34.3 'a fork racing with the establishment of a sibling's failure being accepted in either
	order and never signaling on account of that failure' (§10.5), order acceptanceThenFailure:
	the first child fails only once the owner's second fork has been accepted. The fork answers
	its result, its child — begun or not — is cancelled, and the join signals the one failure."
	log := self newLog.
	script := ScheduleScript named: #acceptanceThenFailure.
	script checkpoint: #scopeForkAccepted for: 'owner423b' occurrence: 2.
	script checkpoint: #firstChildFails for: 'failer423b'.
	script order: #scopeForkAccepted before: #firstChildFails.
	self runSchedule: script during: [
		owner := Task execute: [
			Processor activeProcess name: 'owner423b'.
			TaskScope run: [ :scope |
				| second |
				scope fork: [
					Processor activeProcess name: 'failer423b'.
					Checkpoint reach: #firstChildFails.
					1 / 0 ].
				second := scope fork: [ ConformanceStructuredCase spinUntilCancelled ].
				ConformanceStructuredCase logEntry: #forked in: log.
				ConformanceStructuredCase logEntry: second outcome isCancelled in: log.
				[ scope join ] on: ScopeFailure do: [ :failure |
					ConformanceStructuredCase logEntry: failure failures size in: log.
					failure return: nil ].
				#ownerContinued ] ].
		self settle: owner observation ].
	self assert: #ownerContinued equals: owner observation value.
	self assert: #(#forked true 1) asArray equals: (self entriesOf: log)
]

{ #category : #tests }
ConformanceScopeTest >> testTheOwnerCancelsAScopeWithoutChildren [
	<conforms: 'F-34.3-412'>
	| log var theScope answer |
	"§34.3 'an owner cancelling an open scope that has no children and then joining: the scope
	recording Cancelled by its owner, the join returning the scope, and the owner continuing'
	(§10.5, §10.7). cancel answers the scope, which stays open and has recorded nothing yet; a
	second cancel changes nothing. After the join the owner passes cancellation points and
	leaves the scope with its answer."
	log := self newLog.
	answer := TaskScope run: [ :scope |
		theScope := scope.
		self log: scope isCancelled in: log.
		self log: scope cancel == scope in: log.
		self log: scope isCancelled in: log.
		self log: scope state in: log.
		self log: scope recordedOutcome in: log.
		self log: scope cancel == scope in: log.
		self log: scope join == scope in: log.
		self log: scope recordedOutcome in: log.
		Processor yield.
		self log: scope join == scope in: log.
		#answer ].
	self
		assert: #(false true true #open nil true true #cancelledByOwner true) asArray
		equals: (self entriesOf: log).
	self assert: #answer equals: answer.
	self assert: #exited equals: theScope state.
	self assert: #cancelledByOwner equals: theScope recordedOutcome.
	self assert: theScope isCancelled.
	self should: [ theScope cancel ] raise: ScopeStateError
]

{ #category : #tests }
ConformanceScopeTest >> testTheOwnerCancelsAfterItsOnlyChildSucceeded [
	<conforms: 'F-34.3-413'>
	| log effects |
	"§34.3 'an owner cancelling a scope after its only child has settled successfully: the join
	returning, the child's result remaining observable through its handle, and the child's
	effects remaining' (§10.5, §8.10): the scope had not settled, so it records that its owner
	cancelled it, and it rewrites no child outcome."
	log := self newLog.
	effects := self newFlag.
	TaskScope run: [ :scope |
		| only |
		only := scope fork: [ effects at: 1 put: 7. 42 ].
		self log: only value in: log.
		scope cancel.
		self log: only value in: log.
		self log: scope join == scope in: log.
		self log: only value in: log.
		self log: only outcome isSucceeded in: log.
		self log: scope recordedOutcome in: log ].
	self assert: #(42 42 true 42 true #cancelledByOwner) asArray equals: (self entriesOf: log).
	self assert: 7 equals: (effects at: 1)
]

{ #category : #tests }
ConformanceScopeTest >> testTheOwnerTakesTheFirstResultAndCancelsTheRest [
	<conforms: 'F-34.3-414'>
	| log started answer |
	"§34.3 'an owner that observes the result of one child, cancels the scope while a sibling
	waits at a cancellation point, and joins: the sibling settling as cancelled, the join
	returning, a result request for the sibling signaling the no-result condition of a cancelled
	child, and the owner continuing after the scope with the first result' (§10.5's example,
	§10.3). The sibling is parked when the owner cancels; its cleanup has run when the join
	returns."
	log := self newLog.
	started := self newFlag.
	answer := TaskScope run: [ :scope |
		| first second result condition |
		first := scope fork: [ 6 * 7 ].
		second := scope fork: [
			Processor activeProcess name: 'sibling414'.
			[ started at: 1 put: 1.
			  Checkpoint await: #neverArrivesInConformanceScopeTest ]
				ensure: [ ConformanceStructuredCase logEntry: #siblingCleanup in: log ] ].
		result := first value.
		self class waitForFlag: started.
		self waitUntil: [ self isProcessNamed: 'sibling414' waitingOn: #checkpoint ].
		scope cancel.
		self assert: scope == scope join.
		self log: #joined in: log.
		self log: second outcome isCancelled in: log.
		condition := [ second value. nil ] on: NoResult do: [ :noResult | noResult return: noResult ].
		self log: condition outcome isCancelled in: log.
		self log: scope recordedOutcome in: log.
		result ].
	Processor yield.
	self assert: 42 equals: answer.
	self assert: #(#siblingCleanup #joined true true #cancelledByOwner) asArray equals: (self entriesOf: log)
]

{ #category : #tests }
ConformanceScopeTest >> testAScopeItsOwnerCancelledIsLeftWithoutAJoin [
	<conforms: 'F-34.3-415'>
	"§34.3 'the same scope left by normal return and by a non-local return without a join: the
	return completing, and no cancellation being delivered to the owner at scope exit' (§10.8's
	table): either way the exit settles the sibling, whose cleanup has run by then, and
	completes the return; the owner goes on past a cancellation point."
	#( #(#normalReturn #ended) #(#nonLocalReturn #returned) ) do: [ :each |
		| log answer |
		log := self newLog.
		answer := self firstResultLeavingBy: each first log: log.
		self log: #left in: log.
		Processor yield.
		self assert: each last -> 42 equals: answer.
		self assert: #(#siblingCleanup #left) asArray equals: (self entriesOf: log) ]
]

{ #category : #tests }
ConformanceScopeTest >> testTheOwnersHandlersAndRestartsStayInForceAfterItCancelledTheScope [
	<conforms: 'F-34.3-416'>
	| log answer |
	"§10.5: the owner is not cancelled, and its handlers and restarts stay in force, those it
	established outside the scope and those inside it, before it cancelled the scope. They
	receive what it signals after the join: a resumed signal lets it go on, a chosen restart
	inside the scope too, and one outside leaves the scope."
	log := self newLog.
	answer := [ [ TaskScope run: [ :scope |
			[ [ scope fork: [ ConformanceStructuredCase spinUntilCancelled ].
			    scope cancel.
			    scope join.
			    self log: (Notification signal: 'outside') in: log.
			    self log: [ 1 / 0 ] value in: log ]
					withRestart: #inside
					do: [ :given | self log: given in: log. 1 / 0 ].
			  #continued ]
				on: ZeroDivide
				do: [ :error | (error hasRestart: #inside)
					ifTrue: [ error invokeRestart: #inside with: #chosenInside ]
					ifFalse: [ error invokeRestart: #outside with: #chosenOutside ] ] ] ]
				withRestart: #outside
				do: [ :given | given ] ]
		on: Notification
		do: [ :notification | notification resume: #resumedOutside ].
	self assert: #chosenOutside equals: answer.
	self assert: #(#resumedOutside #chosenInside) asArray equals: (self entriesOf: log)
]

{ #category : #tests }
ConformanceScopeTest >> testAFailingCleanupInAScopeItsOwnerCancelledIsSignalled [
	<conforms: 'F-34.3-417'>
	| log started |
	"§34.3 'a scope that its owner has cancelled, with a child whose cancellation cleanup signals
	an unhandled exception: the join signaling the scope failure, and a handler of the owner
	handling it' (§8.9, §10.5): the scope contains a cancellation, no failure. The scope failure
	names the one failure and keeps the cancellation information, and the scope records Failed."
	log := self newLog.
	started := self newFlag.
	TaskScope run: [ :scope |
		scope fork: [
			[ started at: 1 put: 1.
			  ConformanceStructuredCase spinUntilCancelled ]
				ensure: [ Error signal: 'the cleanup fails' ] ].
		self class waitForFlag: started.
		scope cancel.
		[ scope join. self log: #joined in: log ]
			on: ScopeFailure
			do: [ :failure |
				self log: failure failures size in: log.
				self log: failure failures first messageText in: log.
				self log: failure cancellation notNil in: log.
				failure return: nil ].
		Processor yield.
		self log: scope recordedOutcome in: log ].
	self assert: #(1 'the cleanup fails' true #failed) asArray equals: (self entriesOf: log)
]

{ #category : #tests }
ConformanceScopeTest >> testACancelledBodyIsRecordedAlsoWhenEveryChildHadCompleted [
	"§10.5 on Successful: 'Every child completed successfully, with no accepted cancellation'. The body
	is cancelled after its only child has settled, so that the exit has nothing left to wait for; the
	scope records Cancelled all the same (§10.8)."
	| log started owner |
	log := self newLog.
	started := SharedStorage size: 1 initial: 0.
	owner := Task execute: [
		| var theScope |
		[ TaskScope run: [ :scope |
			theScope := scope.
			(scope fork: [ #completed ]) value.
			started at: 1 put: 1.
			ConformanceStructuredCase spinUntilCancelled ] ]
				ensure: [ ConformanceStructuredCase logEntry: theScope recordedOutcome in: log ] ].
	ConformanceStructuredCase waitForFlag: started.
	owner cancel.
	self settle: owner observation.
	self assert: owner observation isCancelled.
	self assert: #(#cancelled) asArray equals: (self entriesOf: log)
]

{ #category : #support }
ConformanceScopeTest class >> waitInACleanup: aWay log: aLog started: aFlag [
	"The body of an inner scope runs until its process is cancelled, while a child of it and one of the outer
	scope run: in the body itself, in the join (#cancelledInTheJoin; the inner child then ends after the outer
	one), or in that of an operation in a transaction. aLog gets what its cleanup block finds: whether the
	inner and the outer scope have cancelled their children, and whether a scope that the block opens has.
	Then the block waits for the inner child to end, or joins one of the scopes, and the log gets how the
	child ended, and before what settle:in:childEnding:by:log: logs. #childFails: the inner child ends by a
	failure. A block that finds its children not cancelled does not wait, for that would be for ever."
	TaskScope run: [ :outer | | outerBegan outerEnded |
		outerBegan := SharedStorage size: 1 initial: 0.
		outerEnded := SharedStorage size: 1 initial: 0.
		outer fork: [
			[ outerBegan at: 1 put: 1. self spinUntilCancelled ] ensure: [ outerEnded at: 1 put: 1 ] ].
		self waitForFlag: outerBegan.
		TaskScope run: [ :inner | | began ended child |
			began := SharedStorage size: 1 initial: 0.
			ended := SharedStorage size: 1 initial: 0.
			child := inner fork: [
				[ began at: 1 put: 1. self spinUntilCancelled ] ensure: [
					aWay == #cancelledInTheJoin ifTrue: [ self waitForFlag: outerEnded ].
					ended at: 1 put: 1.
					aWay == #childFails ifTrue: [ Error signal: 'the cleanup fails' ] ] ].
			self waitForFlag: began.
			[ aFlag at: 1 put: 1.
			aWay == #cancelledInTheJoin ifTrue: [ inner join ].
			aWay == #cancelledInATransaction ifTrue: [ Transaction atomic: [
				(Array with: 1 with: 2) parallelCollect: [ :each | self spinUntilCancelled. each ] ] ].
			self spinUntilCancelled ] ensure: [
				self logEntry: inner isCancelled in: aLog.
				self logEntry: outer isCancelled in: aLog.
				TaskScope run: [ :own |
					self logEntry: (own fork: [ 6 ]) value in: aLog.
					self logEntry: own isCancelled in: aLog ].
				(inner isCancelled and: [ outer isCancelled ]) ifTrue: [
					self settle: inner in: outer childEnding: ended by: aWay log: aLog.
					self logEntry: child outcome isCancelled in: aLog ] ] ] ]
]

{ #category : #support }
ConformanceScopeTest class >> settle: inner in: outer childEnding: aFlag by: aWay log: aLog [
	"A join delivers the cancellation that the scope has recorded, which ends the cleanup block (§8.4). With
	#joinInAScope the block has opened a scope of its own for it, whose body that ends too: aLog gets whether
	this scope has cancelled its child, as a cleanup block of its body finds it."
	aWay == #join ifTrue: [ [ inner join ] ensure: [ self logEntry: inner recordedOutcome in: aLog ] ].
	aWay == #joinTheOuter ifTrue: [ [ outer join ] ensure: [ self logEntry: outer recordedOutcome in: aLog ] ].
	aWay == #joinInAScope ifTrue: [
		TaskScope run: [ :own | | began ended |
			began := SharedStorage size: 1 initial: 0.
			ended := SharedStorage size: 1 initial: 0.
			own fork: [ [ began at: 1 put: 1. self spinUntilCancelled ] ensure: [ ended at: 1 put: 1 ] ].
			self waitForFlag: began.
			[ inner join ] ensure: [
				self logEntry: own isCancelled in: aLog.
				own isCancelled ifTrue: [ self waitForFlag: ended ] ] ] ].
	self waitForFlag: aFlag
]

{ #category : #support }
ConformanceScopeTest class >> joinInACleanup: aWay log: aLog started: aFlag [
	"The body of a scope runs, its child settled, until its process is cancelled. Then a cleanup block joins the
	scope, or the one around it (#theOuter), or one that it opens (#openedByTheBlock). aLog gets #joined if the
	join returns, #failed if it signals the scope's failure, which the block handles, and #closed; then what the
	child answers, or nil."
	TaskScope run: [ :outer |
		TaskScope run: [ :inner | | scope child |
			scope := aWay == #theOuter ifTrue: [ outer ] ifFalse: [ inner ].
			child := aWay == #noChild ifFalse: [
				scope fork: [ aWay == #childFailed ifTrue: [ KeyNotFound signal ] ifFalse: [ 6 ] ] ].
			child ifNotNil: [ [ child isSettled ] whileFalse: [ Processor yield ] ].
			aWay == #joinedBefore ifTrue: [ inner join ].
			[ aFlag at: 1 put: 1.
			self spinUntilCancelled ] ensure: [
				aWay == #cancelledByTheBlock ifTrue: [ inner cancel ].
				[ aWay == #openedByTheBlock
					ifTrue: [ TaskScope run: [ :own | own fork: [ 7 ]. own join ] ]
					ifFalse: [
						aWay == #childFailed
							ifTrue: [ [ scope join ] on: ScopeFailure do: [ :e | self logEntry: #failed in: aLog. e return: nil ] ]
							ifFalse: [ scope join ] ].
				self logEntry: #joined in: aLog ] ensure: [
					self logEntry: #closed in: aLog.
					(child notNil and: [ aWay ~~ #childFailed ]) ifTrue: [ self logEntry: child value in: aLog ] ] ] ] ]
]

{ #category : #support }
ConformanceScopeTest class >> cancelInACleanup: aWay log: aLog started: aFlag [
	^ Task execute: [
		Processor activeProcess name: 'ownerInACleanup'.
		ConformanceScopeTest waitInACleanup: aWay log: aLog started: aFlag ]
]

{ #category : #tests }
ConformanceScopeTest >> testAJoinInACancelledBodysCleanupDeliversTheCancellation [
	<conforms: 'F-34.3-838'>
	"§10.5, 'a cancellation of the owner accepted before the scope settled': also where every child has finished
	or none was forked, so that it does not depend on the moment at which the last child ends whether the rest
	of the block runs. What has to run stands in an ensure: of its own, and the results can still be read. The
	join returns where the scope had settled before (§10.7), where the owner has cancelled it, and in a scope
	that the block opens (§8.4). A child's failure is signaled in the block."
	{ #finished -> #(#closed 6).
		#noChild -> #(#closed).
		#theOuter -> #(#closed 6).
		#joinedBefore -> #(#joined #closed 6).
		#cancelledByTheBlock -> #(#joined #closed 6).
		#openedByTheBlock -> #(#joined #closed 6).
		#childFailed -> #(#failed #joined #closed) } do: [ :row | | log started owner |
			log := self newLog.
			started := self newFlag.
			owner := Task execute: [
				ConformanceScopeTest joinInACleanup: row key log: log started: started ].
			self class waitForFlag: started.
			owner cancel.
			self settle: owner observation.
			self assert: row value asArray equals: (self entriesOf: log).
			self assert: owner observation isCancelled ]
]

{ #category : #tests }
ConformanceScopeTest >> testTheChildrenAreCancelledBeforeACancelledBodysCleanup [
	"§10.8, 'A body failure or accepted body cancellation requests cancellation of unfinished children', and
	§8.6: an accepted cancellation ends the body of every scope that the owner is in, so all of them ask as it
	is accepted, in a body as at a join, and a cleanup block may wait for a child of any of them. A scope
	that the block opens is not concerned (§8.4). The owner's cancellation goes on after the block (§10.5),
	and a failure of the child takes its place, retaining it (§10.8's table, 'Accepted cancellation, Failed')."
	| var log var started var owner |
	{ #wait -> #(true true 6 false true).
		#join -> #(true true 6 false #cancelled).
		#joinTheOuter -> #(true true 6 false #cancelled).
		#joinInAScope -> #(true true 6 false true).
		#cancelledInTheJoin -> #(true true 6 false true).
		#cancelledInATransaction -> #(true true 6 false true).
		#childFails -> #(true true 6 false false) } do: [ :row |
			log := self newLog.
			started := self newFlag.
			owner := self class cancelInACleanup: row key log: log started: started.
			self class waitForFlag: started.
			(#(#cancelledInTheJoin #cancelledInATransaction) includes: row key) ifTrue: [
				self waitUntil: [ self isProcessNamed: 'ownerInACleanup' waitingOn: #scope ] ].
			owner cancel.
			self settle: owner observation.
			self assert: row value asArray equals: (self entriesOf: log).
			row key == #childFails
				ifFalse: [ self assert: owner observation isCancelled ]
				ifTrue: [ | failure |
					failure := owner observation awaitOutcome failureDescription.
					self assert: #ScopeFailure equals: failure className.
					self assert: failure retainsCancellation.
					self assert: #ScopeFailure equals: failure causes first className ] ]
]

{ #category : #support }
ConformanceScopeTest class >> leaveAFailingScopeBy: aWay leaving: aFlag released: aRelease [
	"A transfer takes the place of the body's failure and arrives with #left once the scope has settled: return:
	and ^ of a handler outside, or a restart outside. aFlag is set as it begins, and the child's cleanup block
	waits for aRelease."
	Processor activeProcess name: 'leavingOwner'.
	^ [ [ [ Notification signal ] on: Notification do: [ :entered |
		TaskScope run: [ :scope | | began |
			began := SharedStorage size: 1 initial: 0.
			scope fork: [ [ began at: 1 put: 1. self spinUntilCancelled ] ensure: [ self waitForFlag: aRelease ] ].
			self waitForFlag: began.
			[ ZeroDivide signal ] ensure: [
				aFlag at: 1 put: 1.
				aWay == #completion ifTrue: [ entered return: #left ].
				aWay == #restart ifTrue: [ [ Error signal ] on: Error do: [ :e | e invokeRestart: #outside ] ].
				Warning signal ] ] ] ]
					withRestart: #outside do: [ #left ] ]
						on: Warning do: [ :e | ^ #left ]
]

{ #category : #tests }
ConformanceScopeTest >> testAnOwnersCancellationPrecedesATransferOutOfAFailingBody [
	"§10.8: 'Where a transfer replaces that failure, the transfer completes after settlement, unless a child
	failure or a cancellation of the owner itself takes precedence'. The owner is cancelled while the transfer
	waits for the child, and ends as cancelled; without that the transfer arrives."
	#(#completion #restart #return) do: [ :way |
		#(true false) do: [ :cancels | | leaving release owner |
			leaving := self newFlag.
			release := self newFlag.
			owner := Task execute: [
				ConformanceScopeTest leaveAFailingScopeBy: way leaving: leaving released: release ].
			self class waitForFlag: leaving.
			self waitUntil: [ self isProcessNamed: 'leavingOwner' waitingOn: #scope ].
			cancels ifTrue: [ owner cancel ].
			release at: 1 put: 1.
			self settle: owner observation.
			cancels
				ifTrue: [ self assert: owner observation isCancelled ]
				ifFalse: [ self assert: #left equals: owner observation value ] ] ]
]

{ #category : #tests }
ConformanceScopeTest >> testAClosedActorsTurnWaitsForItsChildrenInACleanup [
	"The same for a turn, whose cancellation closing the actor requests (§15.7)."
	| log started control actor |
	log := self newLog.
	started := self newFlag.
	control := Actor spawn: ConformanceStructuredActor with: (ActorSpec build: [ :spec |
		spec name: 'closedInAScope'; arguments: log ]).
	actor := control reference.
	actor send: #waitInACleanupUntilClosed: with: started.
	self class waitForFlag: started.
	control close.
	self waitUntil: [ actor isTerminated ].
	self assert: #(true true 6 false true) asArray equals: (self entriesOf: log)
]

{ #category : #support }
ConformanceScopeTest >> cancelTheOwnerOfACancelledScopeAt: aSymbol log: aLog [
	"A Task cancels its scope and waits for the child, which the script holds in its cleanup: in
	the join when aSymbol is #join, in the scope's exit when it is #exit. Parked there it is
	cancelled itself, and only then the child goes on. Answer the task's settled observation."
	| script var owner |
	script := ScheduleScript named: aSymbol.
	script checkpoint: #childCleanup for: 'child418'.
	script checkpoint: #ownerCancelled.
	script order: #ownerCancelled before: #childCleanup.
	self runSchedule: script during: [
		owner := Task execute: [
			Processor activeProcess name: 'owner418'.
			TaskScope run: [ :scope |
				| started |
				started := SharedStorage size: 1 initial: 0.
				scope fork: [
					Processor activeProcess name: 'child418'.
					[ started at: 1 put: 1.
					  ConformanceStructuredCase spinUntilCancelled ]
						ensure: [
							Checkpoint reach: #childCleanup.
							ConformanceStructuredCase logEntry: #childCleanedUp in: aLog ] ].
				ConformanceStructuredCase waitForFlag: started.
				scope cancel.
				aSymbol == #join ifTrue: [
					[ scope join.
					  ConformanceStructuredCase logEntry: #joined in: aLog ]
						ensure: [ ConformanceStructuredCase logEntry: scope recordedOutcome in: aLog ] ] ].
			ConformanceStructuredCase logEntry: #afterTheScope in: aLog ].
		Checkpoint await: #childCleanup.
		self waitUntil: [ self isProcessNamed: 'owner418' waitingOn: #scope ].
		owner cancel.
		Checkpoint reach: #ownerCancelled.
		self settle: owner observation ].
	^ owner observation
]

{ #category : #tests }
ConformanceScopeTest >> testTheOwnersOwnCancellationPassesAScopeItCancelled [
	<conforms: 'F-34.3-418'>
	| joinLog exitLog |
	"§34.3 'a cancellation of the owner accepted while it joins a scope that it has cancelled: the
	join not returning, and the owner ending as cancelled' (§8.9, §10.5, §10.7): the scope settles
	and records that its owner cancelled it, and the join delivers the owner's own cancellation.
	So does the exit of a scope left without a join (§10.8's table), where the return does not
	complete."
	joinLog := self newLog.
	self assert: (self cancelTheOwnerOfACancelledScopeAt: #join log: joinLog) isCancelled.
	self assert: #(#childCleanedUp #cancelledByOwner) asArray equals: (self entriesOf: joinLog).
	exitLog := self newLog.
	self assert: (self cancelTheOwnerOfACancelledScopeAt: #exit log: exitLog) isCancelled.
	self assert: #(#childCleanedUp) asArray equals: (self entriesOf: exitLog)
]

{ #category : #tests }
ConformanceScopeTest >> testAForkAfterTheOwnersCancelDoesNotBegin [
	<conforms: 'F-34.3-420'>
	| log ran |
	"§34.3 'a fork after scope cancellation by the owner being accepted, its child settling as
	cancelled without running its body' (§10.5, §8.2): with a body that sends nothing and with one
	that would log. The scope stays open, and the join returns."
	log := self newLog.
	ran := self newLog.
	TaskScope run: [ :scope |
		| silent logging |
		scope cancel.
		silent := scope fork: [ 42 ].
		logging := scope fork: [ ConformanceStructuredCase logEntry: #begun in: ran ].
		self log: scope state in: log.
		self log: silent outcome isCancelled in: log.
		self log: logging outcome isCancelled in: log.
		self log: scope state in: log.
		self log: scope join == scope in: log.
		self log: scope recordedOutcome in: log ].
	self assert: #(#open true true #open true #cancelledByOwner) asArray equals: (self entriesOf: log).
	self assert: (self entriesOf: ran) isEmpty
]

{ #category : #tests }
ConformanceScopeTest >> testACancelAfterTheScopeSettledChangesNothing [
	<conforms: 'F-34.3-421'>
	| log |
	"§34.3 'scope cancellation by the owner after the scope has settled as Successful leaving the
	recorded outcome unchanged, a repeated join returning the scope' (§10.5: the recorded outcome
	is immutable). The settled scope takes on no condition either."
	log := self newLog.
	TaskScope run: [ :scope |
		| only |
		only := scope fork: [ 42 ].
		scope join.
		self log: scope recordedOutcome in: log.
		self log: scope cancel == scope in: log.
		self log: scope recordedOutcome in: log.
		self log: scope isCancelled in: log.
		self log: scope join == scope in: log.
		self log: only value in: log ].
	self assert: #(#successful true #successful false true 42) asArray equals: (self entriesOf: log)
]

{ #category : #tests }
ConformanceScopeTest >> testTheFailureHandlerRunsAndTheOwnerContinues [
	<conforms: 'F-34.3-425'>
	"§34.3 'the same handler running, and the owner continuing with no cancellation delivered to
	it afterwards, when the failure of one child cancels its siblings and no cancellation of the
	owner has been accepted, and when the owner has cancelled the scope itself' (§8.9, §10.5,
	E.4). First leg: a child's failure requests the cancellation of the sibling that waits; its
	cleanup runs and it settles before the join delivers. Second leg: the owner cancels the scope,
	and the waiting child's cleanup fails. Either way the owner's handler runs with the one
	failure, which keeps the cancellation information, and the owner passes cancellation points
	and goes on."
	#( #siblingFails #ownerCancels ) do: [ :leg |
		| log started answer |
		log := self newLog.
		started := self newFlag.
		answer := TaskScope run: [ :scope |
			| waiting failure |
			waiting := leg == #siblingFails
				ifTrue: [ scope fork: [
					[ started at: 1 put: 1. Checkpoint await: #neverArrivesInConformanceScopeTest ]
						ensure: [ ConformanceStructuredCase logEntry: #cleanedUp in: log ] ] ]
				ifFalse: [ scope fork: [
					[ started at: 1 put: 1. Checkpoint await: #neverArrivesInConformanceScopeTest ]
						ensure: [ ConformanceStructuredCase logEntry: #cleanedUp in: log. 1 / 0 ] ] ].
			leg == #siblingFails
				ifTrue: [ scope fork: [ ConformanceStructuredCase waitForFlag: started. 1 / 0 ] ]
				ifFalse: [ self class waitForFlag: started. scope cancel ].
			failure := [ scope join. nil ] on: ScopeFailure do: [ :f |
				self log: #handled in: log.
				f return: f ].
			Processor yield.
			self log: failure failures size in: log.
			self log: failure failures first className in: log.
			self log: failure cancellation notNil in: log.
			self log: waiting state in: log.
			#ownerContinued ].
		Processor yield.
		self assert: #ownerContinued equals: answer.
		self
			assert: { #cleanedUp. #handled. 1. #ZeroDivide. true. leg == #siblingFails ifTrue: [ #cancelled ] ifFalse: [ #failed ] }
			equals: (self entriesOf: log) ]
]
