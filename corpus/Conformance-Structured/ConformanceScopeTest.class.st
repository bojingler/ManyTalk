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
  owner lent it gets OwnershipError from fork:, join and state (§10.9).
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
- F-34.3-197 ('actor termination with pending transfers and children holding borrows of actor
  storage', same revision): closing a ConformanceStructuredActor whose turn lends actor storage
  to a child and waits for a pending transfer settles the child and returns the borrow before
  the actor terminates, abandons the transfer, and discards its unit when it arrives late.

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
	writes. Both log when they start (and reach a checkpoint of that name), then yield until they
	are cancelled, logging their cleanup — each into a log of its own, since the two run at once
	and an append is not atomic (see the class comment). The owner reaches #ownerForked, then
	joins when aBoolean is true and yields until it is cancelled otherwise. Its cleanup, which
	runs once TaskScope run: has exited, appends to aLog the entries the children had logged by
	then (child012a's, then child012b's), then #ownerExit, whether each child ended cancelled,
	the live leases the ledger counts, the fault of a write into the borrowed slot and that
	slot's contents."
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
				  ConformanceStructuredCase spinUntilCancelled ]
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
	self assert: #(#sleeperCancelled #ownerCleanup) equals: (self entriesOf: log).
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
	self assert: #(#cleanupStarted #innerCleanup #outerCleanup) equals: (self entriesOf: log).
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
	self assert: #(1 'one child' true) equals: (self entriesOf: log)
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
	self assert: #(#childSettled) equals: (self entriesOf: log).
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
	control operation it tries, fork:, join and state, is OwnershipError. Runtime propagation and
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
				ConformanceStructuredCase logEntry: (ConformanceStructuredCase faultOf: [ reached state ]) in: log.
				#done ]
			under: (BorrowRequest exclusive: footprint).
		self assert: scope == scope join.
		self assert: #settled equals: scope state ].
	self assert: #(#OwnershipError #OwnershipError #OwnershipError) equals: (self entriesOf: log)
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
	self assert: #(#observerUnwound) equals: (self entriesOf: log).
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
	the join runs. Released afterwards, the producer's unit arrives at an abandoned endpoint and
	goes to managed discard, and the endpoint record goes with its producer. Transfers sent to a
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
	self assert: #(#lending #borrowed) equals: (self entriesOf: log).
	self assert: (self liveLeasesOf: atTermination) equals: (self liveLeasesOf: before).
	self assert: (self pendingEndpointsOf: atTermination) equals: (self pendingEndpointsOf: before).
	self assert: (self abandonedEndpointsOf: atTermination) equals: (self abandonedEndpointsOf: before) + 1.
	release at: 1 put: 1.
	self waitUntil: [ (self endpointsOf: self ledgerFootprint) = (self endpointsOf: before) ].
	after := self ledgerFootprint.
	self assert: (self discardedUnitsOf: after) equals: (self discardedUnitsOf: before) + 1.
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
	then releases the first; the join observes all three settled."
	log := self newLog.
	flag := self newFlag.
	TaskScope run: [ :scope |
		| waiting quick answer later |
		waiting := scope fork: [ ConformanceStructuredCase waitForFlag: flag. #waited ].
		quick := scope fork: [ 6 * 7 ].
		answer := quick value.
		self log: answer in: log.
		self log: quick isSettled in: log.
		self log: waiting state in: log.
		later := scope fork: [ answer + 1 ].
		self log: later value in: log.
		self log: waiting isSettled in: log.
		flag at: 1 put: 1.
		scope join.
		self log: waiting value in: log ].
	self assert: #(42 true #pending 43 false #waited) equals: (self entriesOf: log)
]

{ #category : #tests }
ConformanceScopeTest >> testARequestWaitingForAForkIsACancellationPoint [
	<conforms: 'F-34.3-211'>
	| log task outcome entries |
	"§34.3 'a result request waiting for an unsettled child, with owner cancellation accepted
	during the wait settling the scope before delivery' (the revision of 2026-10-19); §10.3,
	§10.8, §8.4; ADR-018 E.7 as amended. The owner — a Task — forks a child that runs until it is
	cancelled and asks for its value; parked on the fork (wait kind #future), it is cancelled. The
	cancellation is accepted at the wait: the statement after value never runs, the owner's
	ensure: block runs, the scope's exit cancels the child, whose cleanup runs, and only then is
	the owner's cancellation delivered — the task ends cancelled, with both cleanups logged. The
	test cancels the owner only once the child has started, so that the child's ensure: is
	established (a fork cancelled before it starts runs no cleanup)."
	log := self newLog.
	task := Task execute: [
		Processor activeProcess name: 'owner211'.
		TaskScope run: [ :scope |
			| child |
			child := scope fork: [
				[ ConformanceStructuredCase logEntry: #childStarted in: log.
				  ConformanceStructuredCase spinUntilCancelled ]
					ensure: [ ConformanceStructuredCase logEntry: #childCleanup in: log ] ].
			[ child value.
			  ConformanceStructuredCase logEntry: #afterValue in: log ]
				ensure: [ ConformanceStructuredCase logEntry: #ownerUnwound in: log ] ] ].
	self waitUntil: [
		((self entriesOf: log) includes: #childStarted)
			and: [ self isProcessNamed: 'owner211' waitingOn: #future ] ].
	task cancel.
	outcome := (self settle: task observation) awaitOutcome.
	self assert: outcome isCancelled.
	self deny: outcome isFailed.
	entries := self entriesOf: log.
	self assert: 3 equals: entries size.
	self assert: #childStarted equals: entries first.
	self assert: (entries includes: #ownerUnwound).
	self assert: (entries includes: #childCleanup)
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
	self assert: #(1 #ZeroDivide 10 #NoResult) equals: (self entriesOf: log).
	self assert: 10 equals: (box at: 1)
]
