"The actor protocol of Kernel-Actors (ADR-017 I, L; spec §13–15): spawning, one-way sends in
acceptance order, a fresh process per turn, exclusion that survives waits, requests, reporting.
The behaviours are ActorTestRecorder actors that log what their turns do into a SharedStorage
(cell 1 the count), so a test reads the order of turns without asking the actor. The rows of
the stage-3 plan are WS-D3's Conformance-Actors (round 2); the tests here are the first versions
of F-34.3-007, F-34.3-113 and F-34.3-115 and run under both executors (manytalk test and manytalk
test --parallel): a test that must see a turn waiting polls RuntimeDiagnostics processes. The
diagnostics of section 31.1 — RuntimeDiagnostics actors and waitChains — are checked where the
waits arise (F-34.3-117's first version). A test that finds the ledger as it was reads its
baseline once the session-wide counts hold still (quiescentLedgerCounts, slice WS-K58): the
children earlier tests left behind settle while a later test runs."
Class {
	#name : #ActorTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #support }
ActorTest >> newLog [
	"A log for ActorTestRecorder: cell 1 counts the entries that follow it."
	^ SharedStorage size: 64 initial: 0
]

{ #category : #support }
ActorTest >> entriesOf: aLog [
	"The logged entries, oldest first."
	| count |
	count := aLog at: 1.
	^ (2 to: count + 1) collect: [ :i | aLog at: i ]
]

{ #category : #support }
ActorTest >> recorderOn: aLog named: aString [
	"A recorder actor logging into aLog; answers its reference."
	^ (Actor spawn: ActorTestRecorder with: (ActorSpec build: [ :spec | spec name: aString; arguments: aLog ])) reference
]

{ #category : #support }
ActorTest >> waitUntil: aBlock [
	"Yield until aBlock answers true (another worker or process makes progress meanwhile)."
	1 to: 200000 do: [ :i |
		aBlock value ifTrue: [ ^ self ].
		Processor yield ].
	self fail: 'the awaited condition never held'
]

{ #category : #support }
ActorTest >> isProcessNamed: aString waitingOn: aKind [
	"Whether a process named aString — an actor's turn carries the actor's name — is parked on
	a wait of aKind (RuntimeDiagnostics processes rows: { pid. name. band. state. waitKind.
	steps. pool })."
	^ RuntimeDiagnostics processes anySatisfy: [ :row |
		(row at: 2) = aString and: [ (row at: 4) == #waiting and: [ (row at: 5) == aKind ] ] ]
]

{ #category : #tests }
ActorTest >> testSpawnAnswersAControlAndASharedReference [
	| control reference |
	control := Actor spawn: ActorTestRecorder with: (ActorSpec named: 'spawned').
	reference := control reference.
	self assert: (control isKindOf: ActorControl).
	self assert: (reference isKindOf: ActorReference).
	self assert: control reference == reference.
	self assert: #accepting equals: reference state.
	self assert: #accepting equals: control state.
	self assert: reference isAccepting.
	self assert: 'spawned' equals: reference name.
	self assert: (Actor spawn: ActorTestRecorder) reference name isNil.
	"The reference crosses boundaries; the owner-bound control does not (ADR-011 C.5)."
	self assert: reference == ([ reference ] future value).
	self should: [ [ control ] future ] raise: BoundaryViolation
]

{ #category : #tests }
ActorTest >> testSendsRunInAcceptanceOrder [
	"§15.3: the sends of one process to one actor keep its program order."
	| log recorder |
	log := self newLog.
	recorder := self recorderOn: log named: 'ordered'.
	self assert: recorder == (recorder send: #note: with: #one).
	recorder send: #note: with: #two.
	recorder send: #note: with: #three.
	(recorder request: #yourself) value.
	self assert: #(#one #two #three) asArray equals: (self entriesOf: log) asArray
]

{ #category : #tests }
ActorTest >> testWaitingTurnKeepsExclusion [
	"F-34.3-007: a turn that waits on a future keeps the actor's exclusion — a message accepted
	meanwhile starts only after the waiting turn ended (§13.1)."
	| log flag recorder gate |
	log := self newLog.
	flag := SharedStorage size: 1 initial: 0.
	recorder := self recorderOn: log named: 'waiter'.
	gate := [ [ (flag at: 1) = 0 ] whileTrue: [ Processor yield ]. #open ] future.
	recorder send: #waitOn: with: gate.
	recorder send: #note: with: #second.
	self waitUntil: [ self isProcessNamed: 'waiter' waitingOn: #future ].
	self deny: ((self entriesOf: log) includes: #second).
	flag at: 1 put: 1.
	(recorder request: #yourself) value.
	self assert: #(#waitStarted #waitEnded #second) asArray equals: (self entriesOf: log) asArray
]

{ #category : #tests }
ActorTest >> testTurnParkedOnARequestKeepsExclusion [
	"F-34.3-113 (first version): a turn parked on a request to another actor keeps its actor's
	exclusion until the request completes and the turn ends."
	| log flag asker busy row edge |
	log := self newLog.
	flag := SharedStorage size: 1 initial: 0.
	asker := self recorderOn: log named: 'asker'.
	busy := self recorderOn: nil named: 'busy'.
	busy send: #holdUntil: with: flag.
	asker send: #ask: with: busy.
	asker send: #note: with: #later.
	"busy's init turn ended too: its holdUntil: turn is the active one (a message's turn has its pid
	from its acceptance on, so asker's turn can park while busy's init turn still runs)."
	self waitUntil: [ (self isProcessNamed: 'asker' waitingOn: #future)
		and: [ ((self actorRowNamed: 'busy') at: 7) >= 1 ] ].
	self deny: ((self entriesOf: log) includes: #later).
	"Section 31.1: the waiting actor keeps its turn — its active turn is the waiting process, the
	later message queued — and its request to busy is queued behind busy's active turn."
	row := self actorRowNamed: 'asker'.
	self assert: (row at: 3) notNil.
	self assert: 1 equals: (row at: 4).
	edge := self edgeOf: 'asker' in: (self waitChainOf: 'asker' size: 1).
	self assert: (row at: 3) equals: (edge at: 1).
	self assert: #future equals: (edge at: 3).
	self assert: #queued equals: (edge at: 4).
	self assert: 'busy' equals: (edge at: 5).
	self assert: ((self actorRowNamed: 'busy') at: 3) equals: (edge at: 6).
	self assert: (edge at: 7).
	flag at: 1 put: 1.
	(asker request: #yourself) value.
	self assert: #(#askStarted #askEnded #later) asArray equals: (self entriesOf: log) asArray
]

{ #category : #tests }
ActorTest >> testLaterMessageRunsInAFreshProcess [
	"F-34.3-115: a later-message continuation runs in a fresh process — other pid and Process
	identity, no handler of the earlier turn, the process-local default, no dynamic binding of
	the earlier turn (§13.2–13.3, §15.9.4)."
	| log recorder first second |
	log := self newLog.
	recorder := self recorderOn: log named: 'continuing'.
	first := (recorder request: #process) value.
	second := (recorder request: #process) value.
	self deny: first == second.
	self deny: first isActiveProcess.
	recorder send: #catchAroundLater.
	self settle: recorder.
	recorder send: #setLocalThenLater.
	self settle: recorder.
	recorder send: #bindThenLater.
	self settle: recorder.
	self assert: #(#handlerTurnEnded #laterStarted #default #unbound) asArray equals: (self entriesOf: log) asArray
]

{ #category : #support }
ActorTest >> settle: anActorReference [
	"Two request round trips: after the first, every message sent before it has ended its
	turn; after the second, so has every message those turns sent to the actor."
	(anActorReference request: #yourself) value.
	(anActorReference request: #yourself) value
]

{ #category : #tests }
ActorTest >> testCurrentActorInsideAndOutsideATurn [
	| recorder |
	recorder := self recorderOn: nil named: 'current'.
	self assert: Actor current isNil.
	self should: [ Actor currentControl ] raise: OwnershipError.
	self assert: recorder == (recorder request: #currentActor) value.
	self assert: (recorder request: #controlMatches) value.
	"A method that answers self answers the actor's reference (ADR-017 C.5)."
	self assert: recorder == (recorder request: #yourself) value
]

{ #category : #tests }
ActorTest >> testArgumentsMustBeAdmissible [
	"§15.1, §34.1: a message carries deeply shareable values, actor references and protocol
	objects; a process-owned object or an ordinary block is refused before acceptance."
	| log recorder |
	log := self newLog.
	recorder := self recorderOn: log named: 'strict'.
	self should: [ recorder send: #note: with: (Array new: 2) ] raise: BoundaryViolation.
	self should: [ recorder send: #note: with: [ 3 ] ] raise: BoundaryViolation.
	self should: [ recorder send: #note: with: (OrderedCollection new) ] raise: BoundaryViolation.
	self should: [ recorder send: #note:with: with: 1 ] raise: InvalidArgument.
	recorder send: #note: with: #accepted.
	recorder send: #note: with: recorder.
	(recorder request: #yourself) value.
	self assert: 2 equals: (self entriesOf: log) size.
	self assert: recorder == ((self entriesOf: log) at: 2)
]

{ #category : #tests }
ActorTest >> testSpecIsValidated [
	self should: [ Actor spawn: ActorTestRecorder with: (ActorSpec build: [ :spec | spec capacity: 0 ]) ] raise: InvalidArgument.
	self should: [ Actor spawn: ActorTestRecorder with: (ActorSpec build: [ :spec | spec admission: #maybe ]) ] raise: InvalidArgument.
	self should: [ Actor spawn: ActorTestRecorder with: (ActorSpec build: [ :spec | spec priority: 7 ]) ] raise: InvalidArgument.
	self should: [ Actor spawn: ActorTestRecorder with: (ActorSpec build: [ :spec | spec reporter: 3 ]) ] raise: InvalidArgument.
	self should: [ Actor spawn: ActorTestRecorder with: (ActorSpec build: [ :spec | spec arguments: (Array new: 1) ]) ] raise: BoundaryViolation.
	self should: [ Actor spawn: ActorTestRecorder with: 3 ] raise: InvalidArgument
]

{ #category : #tests }
ActorTest >> testOneWayFailureGoesToTheReporter [
	"§15.4: a failed one-way turn is reported to the actor's reporter, never to the sender; the
	actor stays available (no supervision, ADR-017 open question 3)."
	| reports collector failing |
	reports := self newLog.
	collector := self recorderOn: reports named: 'collector'.
	failing := (Actor spawn: ActorTestRecorder with: (ActorSpec build: [ :spec | spec name: 'failing'; reporter: collector ])) reference.
	failing send: #fail.
	self assert: failing == (failing request: #yourself) value.
	(collector request: #yourself) value.
	self assert: #(#failed #fail) asArray equals: (self entriesOf: reports) asArray.
	self assert: #accepting equals: failing state
]

{ #category : #tests }
ActorTest >> testRequestsAnswerReplies [
	"§15.5: a request answers a Task whose observation is the reply future."
	| log recorder task |
	log := self newLog.
	recorder := self recorderOn: log named: 'replying'.
	task := recorder request: #note: with: #asked.
	self assert: (task isKindOf: Task).
	self assert: recorder == task value.
	self assert: task observation isCompleted.
	self should: [ (recorder request: #fail) value ] raise: Error.
	self assert: (recorder request: #fail) awaitOutcome isFailed
]

{ #category : #tests }
ActorTest >> testInitFailureTerminatesTheActor [
	"ADR-017 E.1: an init failure closes the actor; it terminates and later sends fail before
	acceptance (§15.8)."
	| actor |
	actor := (Actor spawn: ActorTestFailingInit) reference.
	self waitUntil: [ actor isTerminated ].
	self should: [ actor send: #yourself ] raise: ActorUnavailable
]

{ #category : #tests }
ActorTest >> testRequestTaskCarriesNoSchedulingPermission [
	"§13.3, §8.11.6: the actor selects pool and priority; a requester cannot change them."
	| recorder task |
	recorder := self recorderOn: nil named: 'scheduled'.
	task := recorder request: #yourself.
	self should: [ task priority: 2 ] raise: OwnershipError.
	self assert: recorder == task value
]

{ #category : #tests }
ActorTest >> testRepliesMustBeAdmissible [
	"§15.5: an ordinary reply is boundary-valid; an actor-owned result fails the request with
	a safe BoundaryViolation, and the actor stays available."
	| recorder |
	recorder := self recorderOn: nil named: 'owner'.
	self should: [ (recorder request: #newCollection) value ] raise: BoundaryViolation.
	self assert: recorder == (recorder request: #yourself) value
]

{ #category : #tests }
ActorTest >> testCancellingAQueuedRequestWithdrawsIt [
	"§15.6, ADR-017 D.2: before turn start, cancellation withdraws the message — its outcome is
	a cancellation at once, its turn never starts, and the remaining messages keep their order."
	| log flag recorder withdrawn kept |
	log := self newLog.
	flag := SharedStorage size: 1 initial: 0.
	recorder := self recorderOn: log named: 'withdrawing'.
	recorder send: #holdUntil: with: flag.
	withdrawn := recorder request: #note: with: #withdrawn.
	kept := recorder request: #note: with: #kept.
	withdrawn cancel.
	self assert: withdrawn awaitOutcome isCancelled.
	self assert: withdrawn observation isCancelled.
	flag at: 1 put: 1.
	self assert: recorder == kept value.
	self assert: #(#holdStarted #holdEnded #kept) asArray equals: (self entriesOf: log) asArray.
	withdrawn cancel.
	self assert: withdrawn awaitOutcome isCancelled
]

{ #category : #tests }
ActorTest >> testCancellingAnActiveRequestIsCooperative [
	"§15.6: after turn start, cancellation is delivered cooperatively at the turn's next
	cancellation point; the actor is not terminated and serves the next message."
	| log flag recorder task |
	log := self newLog.
	flag := SharedStorage size: 1 initial: 0.
	recorder := self recorderOn: log named: 'cooperative'.
	task := recorder request: #holdUntil: with: flag.
	self waitUntil: [ (self entriesOf: log) includes: #holdStarted ].
	task cancel.
	self assert: task awaitOutcome isCancelled.
	self assert: #accepting equals: recorder state.
	recorder send: #note: with: #after.
	self settle: recorder.
	self assert: #(#holdStarted #after) asArray equals: (self entriesOf: log) asArray
]

{ #category : #tests }
ActorTest >> testQueuedRequestIsNeverHelpedIntoItsTurn [
	"F-34.3-114: a requester waiting on a request queued behind a busy turn is not helped into
	it — the queued message has no process to run — and the turn starts only after the busy
	turn ended (§13.1, §27.3)."
	| log flag recorder opener |
	log := self newLog.
	flag := SharedStorage size: 1 initial: 0.
	recorder := self recorderOn: log named: 'busy'.
	recorder send: #holdUntil: with: flag.
	opener := [ [ RuntimeDiagnostics processes anySatisfy: [ :row | (row at: 2) = 'requester' and: [ (row at: 4) == #waiting ] ] ]
			whileFalse: [ Processor yield ].
		flag at: 1 put: 1 ] future.
	Processor activeProcess name: 'requester'.
	self assert: recorder == (recorder request: #note: with: #requested) value.
	opener value.
	self assert: #(#holdStarted #holdEnded #requested) asArray equals: (self entriesOf: log) asArray
]

{ #category : #tests }
ActorTest >> testRequestCycleIsBrokenOnlyByCancellation [
	"F-34.3-114, §15.9.1: A's turn waits for a request to B whose turn waits for a request
	queued behind A's turn. Neither a second turn of A starts nor does B's request run on A's
	process; cancelling the request that keeps A's turn waiting ends that turn through its
	protocol, A then serves B's request, and B completes."
	| logA logB a b task |
	logA := self newLog.
	logB := self newLog.
	a := self recorderOn: logA named: 'cycleA'.
	b := self recorderOn: logB named: 'cycleB'.
	task := a request: #relayTo: with: b.
	self waitUntil: [ (self isProcessNamed: 'cycleA' waitingOn: #future) and: [ self isProcessNamed: 'cycleB' waitingOn: #future ] ].
	self assert: #(#relayStarted) asArray equals: (self entriesOf: logA) asArray.
	self assert: #(#askStarted) asArray equals: (self entriesOf: logB) asArray.
	task cancel.
	self assert: task awaitOutcome isCancelled.
	self settle: b.
	self assert: #(#askStarted #askEnded) asArray equals: (self entriesOf: logB) asArray.
	self assert: #(#relayStarted) asArray equals: (self entriesOf: logA) asArray.
	self assert: #accepting equals: a state
]

{ #category : #support }
ActorTest >> actorRowNamed: aString [
	"The newest RuntimeDiagnostics actors record of the actor named aString: { name. state.
	activeTurn. queued. capacity. pendingSenders. turns. failures. referenceHash }."
	^ (RuntimeDiagnostics actors select: [ :row | (row at: 1) = aString ]) last
]

{ #category : #support }
ActorTest >> waitChainOf: aString [
	"The RuntimeDiagnostics waitChains chain { edges. cycle } with an edge of a turn of the actor
	named aString, or nil."
	^ RuntimeDiagnostics waitChains
		detect: [ :chain | (chain at: 1) anySatisfy: [ :edge | (edge at: 2) = aString ] ]
		ifNone: [ nil ]
]

{ #category : #support }
ActorTest >> waitChainOf: aString size: anInteger [
	"The wait chain with an edge of a turn of the actor named aString, from the first look that
	shows it with anInteger edges: a process of the chain woken for nothing (ADR-011 B.2) has no
	edge until it has parked again."
	| var chain |
	self waitUntil: [
		chain := self waitChainOf: aString.
		chain notNil and: [ (chain at: 1) size = anInteger ] ].
	^ chain
]

{ #category : #support }
ActorTest >> edgeOf: aString in: aChain [
	"The edge { pid. actor. waitKind. request. target. targetPid. known } of aChain whose waiting
	process is a turn of the actor named aString."
	^ (aChain at: 1) detect: [ :edge | (edge at: 2) = aString ]
]

{ #category : #tests }
ActorTest >> testActorsSnapshotReportsCountsNotContents [
	"Section 31.1, ADR-017 F.1: RuntimeDiagnostics actors answers one read-only record per actor
	— name, state, active turn, queue length, capacity, waiting senders, turn and failure counts
	and the identity hash of its reference — counts and pids, nothing of the behaviour's state."
	| log flag recorder row after |
	log := self newLog.
	flag := SharedStorage size: 1 initial: 0.
	recorder := (self recorderOn: log named: 'snapshotted' capacity: 4 admission: #reject reporter: nil) reference.
	recorder send: #holdUntil: with: flag.
	recorder send: #note: with: #first.
	recorder send: #note: with: #second.
	self waitUntil: [ (self entriesOf: log) includes: #holdStarted ].
	row := self actorRowNamed: 'snapshotted'.
	self assert: 9 equals: row size.
	self assert: row isReadOnly.
	self assert: #accepting equals: (row at: 2).
	self assert: (row at: 3) isInteger.
	self assert: #(2 4 0 1 0) asArray equals: (row copyFrom: 4 to: 8).
	self assert: recorder identityHash equals: (row at: 9).
	self assert: (RuntimeDiagnostics actors allSatisfy: [ :each | each isReadOnly and: [ each size = 9 ] ]).
	flag at: 1 put: 1.
	self settle: recorder.
	self waitUntil: [ ((self actorRowNamed: 'snapshotted') at: 3) isNil ].
	after := self actorRowNamed: 'snapshotted'.
	self assert: #(0 4 0 6 0) asArray equals: (after copyFrom: 4 to: 8)
]

{ #category : #tests }
ActorTest >> testWaitChainsIdentifyTheRequestCycle [
	"F-34.3-117 (first version), section 31.1: the cycle of section 15.9.1 — A's turn waits for a
	request to B whose active turn waits for a request queued behind A's turn — is one wait chain
	marked as a cycle. Each edge names the waiting turn's pid and actor, the logical wait, the
	destination actor, whether the request is #active or #queued and the turn it depends on, as
	known edges; A keeps its exclusion (its active turn is the waiting one, B's request queued).
	Inspection answers nothing of the actors' contents and resolves nothing: cancelling the
	request that keeps A's turn waiting breaks the cycle."
	| a b task chain edgeA edgeB row |
	a := self recorderOn: self newLog named: 'chainA'.
	b := self recorderOn: self newLog named: 'chainB'.
	task := a request: #relayTo: with: b.
	self waitUntil: [ (self isProcessNamed: 'chainA' waitingOn: #future) and: [ self isProcessNamed: 'chainB' waitingOn: #future ] ].
	chain := self waitChainOf: 'chainA' size: 2.
	self assert: chain isReadOnly.
	self assert: (chain at: 2).
	self assert: 2 equals: (chain at: 1) size.
	edgeA := self edgeOf: 'chainA' in: chain.
	edgeB := self edgeOf: 'chainB' in: chain.
	self assert: #future equals: (edgeA at: 3).
	self assert: #active equals: (edgeA at: 4).
	self assert: 'chainB' equals: (edgeA at: 5).
	self assert: (edgeB at: 1) equals: (edgeA at: 6).
	self assert: #future equals: (edgeB at: 3).
	self assert: #queued equals: (edgeB at: 4).
	self assert: 'chainA' equals: (edgeB at: 5).
	self assert: (edgeA at: 1) equals: (edgeB at: 6).
	self assert: ((edgeA at: 7) and: [ edgeB at: 7 ]).
	row := self actorRowNamed: 'chainA'.
	self assert: (edgeA at: 1) equals: (row at: 3).
	self assert: 1 equals: (row at: 4).
	task cancel.
	self assert: task awaitOutcome isCancelled.
	self settle: b.
	self assert: (self waitChainOf: 'chainA') isNil.
	self assert: (self waitChainOf: 'chainB') isNil
]

{ #category : #tests }
ActorTest >> testWaitChainsStopAtAnUnknownEdge [
	"F-34.3-117, section 31.1: a turn waiting on an independent task's future is a known edge to
	the task's process; the task holding at a checkpoint waits on something the runtime does not
	follow — an unknown edge, where the chain ends, no cycle. The task's checkpoint is named fresh
	per run, an object ID in the name: an arrival is kept for the session (ADR-011 A.1), so a
	second run in one image would find a fixed name arrived and the task would not wait (ADR-028
	O.4 item 2)."
	| log waiter task chain first second go |
	log := self newLog.
	waiter := self recorderOn: log named: 'chainWaiter'.
	go := ('waitChainsGo' , (Array new: 1) objectId printString) asSymbol.
	task := Task execute: [ Processor activeProcess name: 'chainTask'. Checkpoint await: go. #released ].
	waiter send: #waitOn: with: task observation.
	self waitUntil: [ (self isProcessNamed: 'chainWaiter' waitingOn: #future) and: [ self isProcessNamed: 'chainTask' waitingOn: #checkpoint ] ].
	chain := self waitChainOf: 'chainWaiter' size: 2.
	self deny: (chain at: 2).
	self assert: 2 equals: (chain at: 1) size.
	first := (chain at: 1) at: 1.
	second := (chain at: 1) at: 2.
	self assert: 'chainWaiter' equals: (first at: 2).
	self assert: #future equals: (first at: 3).
	self assert: (first at: 4) isNil.
	self assert: (first at: 5) isNil.
	self assert: (second at: 1) equals: (first at: 6).
	self assert: (first at: 7).
	self assert: (second at: 2) isNil.
	self assert: #checkpoint equals: (second at: 3).
	self assert: (second at: 6) isNil.
	self deny: (second at: 7).
	Checkpoint reach: go.
	self assert: #released equals: task value.
	self settle: waiter.
	self assert: #(#waitStarted #waitEnded) asArray equals: (self entriesOf: log) asArray
]

{ #category : #tests }
ActorTest >> testBootSpawnedActorTravelsInTheImage [
	"ADR-017 H, ADR-014 section 5: an actor the boot phase spawned ran its init turn and its first
	message before the build saved the image (the drain to quiescence), and the image carries it
	idle: its reference answers its name and #accepting, its behaviour keeps its state, and later
	messages run as turns on it in its restored region. The log is reset afterwards, so the test
	repeats within one session."
	| actor log |
	actor := ActorTestRecorder persisted.
	log := ActorTestRecorder persistedLog.
	self assert: 'persisted' equals: actor name.
	self assert: #accepting equals: actor state.
	self assert: #atBoot equals: (log at: 2).
	self assert: #accepting equals: ((self actorRowNamed: 'persisted') at: 2).
	[ self assert: actor == (actor request: #currentActor) value.
	  actor send: #note: with: #afterOpen.
	  self settle: actor.
	  self assert: #(#atBoot #afterOpen) asArray equals: (self entriesOf: log) asArray ]
		ensure: [ log at: 1 put: 1 ]
]

{ #category : #tests }
ActorTest >> testIndependentWorkGetsNoTurnAuthority [
	"F-34.3-116, §14.3: a future created in a turn cannot capture the behaviour or an
	actor-owned object (BoundaryViolation), nor an unnamed mutable cell (InvalidCapture)."
	| recorder |
	recorder := self recorderOn: nil named: 'isolated'.
	self assert: #rejected equals: (recorder request: #captureSelfInFuture) value.
	self assert: #rejected equals: (recorder request: #captureOwnedInFuture) value.
	self assert: #invalid equals: (recorder request: #captureCellInFuture) value
]

{ #category : #tests }
ActorTest >> testIndependentCoordinatorCompletesThroughALaterMessage [
	"F-34.3-116, §15.9.3: the turn hands an independent coordinator actor references and
	shareable data and ends; the coordinator requests, observes the outcome as data and sends
	the result back as a later message."
	| log recorder other |
	log := self newLog.
	recorder := self recorderOn: log named: 'coordinating'.
	other := self recorderOn: nil named: 'served'.
	recorder send: #coordinateWith: with: other.
	self waitUntil: [ (self entriesOf: log) includes: #succeeded ].
	self assert: #(#coordinationStarted #coordinationTurnEnded #coordinated #succeeded) asArray equals: (self entriesOf: log) asArray
]

{ #category : #support }
ActorTest >> recorderOn: aLog named: aString capacity: anInteger admission: aSymbol reporter: aReporterOrNil [
	"A recorder with a bounded mailbox (Companion §3.1–3.2); answers its control."
	^ Actor spawn: ActorTestRecorder with: (ActorSpec build: [ :spec |
		spec name: aString; arguments: aLog; capacity: anInteger; admission: aSymbol; reporter: aReporterOrNil ])
]

{ #category : #support }
ActorTest >> childCount [
	"Live child records of the admission ledger (RuntimeDiagnostics ledgerCounts)."
	^ RuntimeDiagnostics ledgerCounts at: 1
]

{ #category : #support }
ActorTest >> quiescentLedgerCounts [
	"RuntimeDiagnostics ledgerCounts (§31) once they have held still across 1000 yields in a row
	(slice WS-K58). The counts are session-wide: every accepted actor message holds a child
	record until it settles, and every future and task until it does, so the children an earlier
	test leaves behind settle while a later test runs — the announcements SystemChangeNotifier
	has still to deliver after a test that installs and removes many methods among them. A
	baseline read once the ledger holds still leaves out what earlier tests left running. The
	wait is a polling loop that yields, like waitUntil:, which both executors serve: the
	reference executor runs the other processes at each yield, the parallel one on its other
	workers as well. A ledger that has not held still within 200000 yields fails the test, saying
	so, rather than answering a baseline that is still moving (slice WS-K58b)."
	| var counts var still |
	counts := RuntimeDiagnostics ledgerCounts.
	still := 0.
	1 to: 200000 do: [ :i |
		| now |
		Processor yield.
		now := RuntimeDiagnostics ledgerCounts.
		now = counts
			ifTrue: [
				still := still + 1.
				still = 1000 ifTrue: [ ^ now ] ]
			ifFalse: [
				counts := now.
				still := 0 ] ].
	^ self fail: 'the ledger counts did not hold still for 1000 yields within 200000: '
		, counts printString
]

{ #category : #tests }
ActorTest >> testRejectingMailboxRefusesWhenFull [
	"C-6-007 (without a transfer, A4.4 adds it): a full rejecting mailbox signals MailboxFull
	before acceptance — nothing is accepted, the ledger is as it was — and admits again once a
	queued message's turn started (Companion §3.1–3.2). The last message is awaited in the log,
	not by settle:'s requests: until its turn starts it fills the capacity of 1, and a request sent
	meanwhile is refused as well."
	| log flag recorder before |
	log := self newLog.
	flag := SharedStorage size: 1 initial: 0.
	recorder := (self recorderOn: log named: 'rejecting' capacity: 1 admission: #reject reporter: nil) reference.
	recorder send: #holdUntil: with: flag.
	self waitUntil: [ (self entriesOf: log) includes: #holdStarted ].
	recorder send: #note: with: #queued.
	before := self quiescentLedgerCounts at: 1.
	self should: [ recorder send: #note: with: #refused ] raise: MailboxFull.
	self should: [ recorder request: #note: with: #refused ] raise: MailboxFull.
	self assert: before equals: self childCount.
	flag at: 1 put: 1.
	self waitUntil: [ (self entriesOf: log) includes: #queued ].
	self settle: recorder.
	recorder send: #note: with: #admitted.
	self waitUntil: [ (self entriesOf: log) includes: #admitted ].
	self assert: #(#holdStarted #holdEnded #queued #admitted) asArray equals: (self entriesOf: log) asArray
]

{ #category : #tests }
ActorTest >> testWaitingSendersAreAdmittedInOrder [
	"Companion §3.3–3.6, ADR-017 B.5: senders to a full waiting mailbox wait without holding a
	worker or a record and are admitted in the order they began to wait, each through a slot
	handed to it."
	| log flag recorder first second var row var chains |
	log := self newLog.
	flag := SharedStorage size: 1 initial: 0.
	recorder := (self recorderOn: log named: 'waiting' capacity: 1 admission: #wait reporter: nil) reference.
	recorder send: #holdUntil: with: flag.
	self waitUntil: [ (self entriesOf: log) includes: #holdStarted ].
	recorder send: #note: with: #queued.
	first := Task execute: [ Processor activeProcess name: 'firstSender'. recorder send: #note: with: #first. #sent ].
	self waitUntil: [ self isProcessNamed: 'firstSender' waitingOn: #mailbox ].
	second := Task execute: [ Processor activeProcess name: 'secondSender'. recorder send: #note: with: #second. #sent ].
	self waitUntil: [ self isProcessNamed: 'secondSender' waitingOn: #mailbox ].
	"Section 31.1: both senders are counted and each waits on a known #pending edge to the
	actor's active turn. Each look is repeated until it shows both: a sender woken for nothing
	(ADR-011 B.2) is not counted until it has parked again."
	self waitUntil: [ row := self actorRowNamed: 'waiting'. (row at: 6) = 2 ].
	self assert: 1 equals: (row at: 4).
	self waitUntil: [
		chains := RuntimeDiagnostics waitChains select: [ :chain | (((chain at: 1) at: 1) at: 5) = 'waiting' ].
		chains size = 2 ].
	chains do: [ :chain | | edge |
		edge := (chain at: 1) at: 1.
		self assert: #mailbox equals: (edge at: 3).
		self assert: #pending equals: (edge at: 4).
		self assert: (row at: 3) equals: (edge at: 6).
		self assert: (edge at: 7) ].
	flag at: 1 put: 1.
	self assert: #sent equals: first value.
	self assert: #sent equals: second value.
	self settle: recorder.
	self assert: #(#holdStarted #holdEnded #queued #first #second) asArray equals: (self entriesOf: log) asArray
]

{ #category : #tests }
ActorTest >> testCancellingAWaitingSenderAcceptsNothing [
	"C-6-008, cancellation first (Companion §3.4): waiting admission is a cancellation point —
	the send stays unaccepted, no record is left behind, and the actor never sees the message."
	| log flag recorder sender before |
	log := self newLog.
	flag := SharedStorage size: 1 initial: 0.
	recorder := (self recorderOn: log named: 'cancelled' capacity: 1 admission: #wait reporter: nil) reference.
	recorder send: #holdUntil: with: flag.
	self waitUntil: [ (self entriesOf: log) includes: #holdStarted ].
	recorder send: #note: with: #queued.
	before := self quiescentLedgerCounts at: 1.
	sender := Task execute: [ Processor activeProcess name: 'waitingSender'. recorder request: #note: with: #never. #sent ].
	self waitUntil: [ self isProcessNamed: 'waitingSender' waitingOn: #mailbox ].
	sender cancel.
	self assert: sender awaitOutcome isCancelled.
	self assert: before equals: self childCount.
	flag at: 1 put: 1.
	self settle: recorder.
	self assert: #(#holdStarted #holdEnded #queued) asArray equals: (self entriesOf: log) asArray
]

{ #category : #tests }
ActorTest >> testAcceptanceBeforeCancellationKeepsTheMessage [
	"C-6-008, acceptance first (Companion §3.4): the woken sender's request is accepted and its
	reply handle established before the pending cancellation is delivered to the sender, which
	then unwinds; the accepted message still runs."
	| script log flag recorder var sender |
	script := ScheduleScript named: #acceptedFirst.
	script checkpoint: #cancelSent.
	script checkpoint: #actorAccepted for: 'acceptedSender'.
	script order: #cancelSent before: #actorAccepted.
	log := self newLog.
	flag := SharedStorage size: 1 initial: 0.
	recorder := (self recorderOn: log named: 'accepting' capacity: 1 admission: #wait reporter: nil) reference.
	self runSchedule: script during: [
		recorder send: #holdUntil: with: flag.
		self waitUntil: [ (self entriesOf: log) includes: #holdStarted ].
		recorder send: #note: with: #queued.
		sender := Task execute: [ Processor activeProcess name: 'acceptedSender'. recorder request: #note: with: #accepted. #sent ].
		self waitUntil: [ self isProcessNamed: 'acceptedSender' waitingOn: #mailbox ].
		flag at: 1 put: 1.
		self waitUntil: [ self isProcessNamed: 'acceptedSender' waitingOn: #checkpoint ].
		sender cancel.
		Checkpoint reach: #cancelSent.
		self assert: sender awaitOutcome isCancelled ].
	self settle: recorder.
	self assert: #(#holdStarted #holdEnded #queued #accepted) asArray equals: (self entriesOf: log) asArray
]

{ #category : #tests }
ActorTest >> testClosingWakesWaitingSendersAndDrainsTheMailbox [
	"C-6-009 (without a transfer), §15.7: closing an actor whose turn runs, with a queued
	request, a queued one-way message and two senders waiting for capacity: both senders learn
	ActorUnavailable, the request fails with ActorTerminated, the one-way message is reported
	#discarded, the active turn is cancelled, and the actor terminates."
	| log reports flag collector control actor request firstWaiter secondWaiter |
	log := self newLog.
	reports := self newLog.
	flag := SharedStorage size: 1 initial: 0.
	collector := self recorderOn: reports named: 'reports'.
	control := self recorderOn: log named: 'closing' capacity: 2 admission: #wait reporter: collector.
	actor := control reference.
	actor send: #holdUntil: with: flag.
	self waitUntil: [ (self entriesOf: log) includes: #holdStarted ].
	request := actor request: #note: with: #queuedRequest.
	actor send: #note: with: #queuedSend.
	firstWaiter := Task execute: [ Processor activeProcess name: 'firstWaiter'. actor send: #note: with: #firstWaiter ].
	secondWaiter := Task execute: [ Processor activeProcess name: 'secondWaiter'. actor request: #note: with: #secondWaiter ].
	self waitUntil: [ (self isProcessNamed: 'firstWaiter' waitingOn: #mailbox) and: [ self isProcessNamed: 'secondWaiter' waitingOn: #mailbox ] ].
	control close.
	self deny: actor isAccepting.
	self should: [ firstWaiter value ] raise: ActorUnavailable.
	self should: [ secondWaiter value ] raise: ActorUnavailable.
	self should: [ request value ] raise: ActorTerminated.
	self assert: request awaitOutcome failureDescription tag == #ActorTerminated.
	self waitUntil: [ actor isTerminated ].
	self assert: #(#holdStarted) asArray equals: (self entriesOf: log) asArray.
	(collector request: #yourself) value.
	self assert: #(#discarded #note:) asArray equals: (self entriesOf: reports) asArray.
	self should: [ actor send: #note: with: #late ] raise: ActorUnavailable.
	control close.
	self assert: #terminated equals: control state
]

{ #category : #tests }
ActorTest >> testClosingReportsEveryDiscardedMessage [
	"Section 15.7 step 5, ADR-017 C.6 (A4.7 review fix): every one-way message closing discards
	is reported #discarded to the reporter actor with its selector. Each report allocates, so
	the Symbol is looked up afresh for every message (MANYTALK_GC_STRESS)."
	| log reports flag collector control actor |
	log := self newLog.
	reports := self newLog.
	flag := SharedStorage size: 1 initial: 0.
	collector := self recorderOn: reports named: 'discardReports'.
	control := self recorderOn: log named: 'discarding' capacity: 8 admission: #reject reporter: collector.
	actor := control reference.
	actor send: #holdUntil: with: flag.
	self waitUntil: [ (self entriesOf: log) includes: #holdStarted ].
	actor send: #note: with: #first.
	actor send: #note: with: #second.
	actor send: #yourself.
	control close.
	flag at: 1 put: 1.
	self waitUntil: [ actor isTerminated ].
	(collector request: #yourself) value.
	self assert: #(#discarded #note: #discarded #note: #discarded #yourself) asArray equals: (self entriesOf: reports) asArray
]

{ #category : #tests }
ActorTest >> testDeniedInitTurnClosesTheActor [
	"ADR-017 E.1, X-27.6.10-02 (A4.7 review fix): when the runtime denies the start of the init
	turn, the init failure closes the actor and is reported; the actor never stays accepting
	with its class as the behaviour. Runs in the fault-injection build and skips elsewhere."
	| reports collector fired var control |
	reports := self newLog.
	collector := self recorderOn: reports named: 'initReports'.
	(collector request: #yourself) value.
	fired := RuntimeFaultInjection failAt: #afterChildAcceptance class: #application operation: #actorTurn nth: 1 during: [
		control := Actor spawn: ActorTestRecorder with: (ActorSpec build: [ :spec |
			spec name: 'deniedInit'; reporter: collector ]) ].
	fired == #notAvailable ifTrue: [ ^ self skip: 'needs feature fault-injection' ].
	self assert: fired == true.
	self assert: #terminated equals: control state.
	self should: [ control reference send: #note: with: #late ] raise: ActorUnavailable.
	(collector request: #yourself) value.
	self assert: #(#failed #newActorBehaviour:) asArray equals: (self entriesOf: reports) asArray
]

{ #category : #tests }
ActorTest >> testATurnClosesItsOwnActor [
	"§15.7, ADR-017 E.2: a turn closes its own actor through Actor currentControl; the closing
	turn's own cancellation is requested with the transition, so it ends at its next
	cancellation point, and the actor terminates."
	| log actor |
	log := self newLog.
	actor := self recorderOn: log named: 'selfClosing'.
	actor send: #closeSelf.
	self waitUntil: [ actor isTerminated ].
	self assert: #(#closing) asArray equals: (self entriesOf: log) asArray.
	self should: [ actor request: #yourself ] raise: ActorUnavailable
]

{ #category : #tests }
ActorTest >> testClosingAnIdleActorTerminatesAtOnce [
	"§15.7 step 7: with no active turn, termination is established at the transition; the
	identity stays valid (§15.8). The reply settles after the turn's cleanup (§15.5), but the
	turn's end may follow it on another worker, so the test waits until the record shows no
	active turn before it closes."
	| control actor |
	control := Actor spawn: ActorTestRecorder with: (ActorSpec named: 'idle').
	actor := control reference.
	(actor request: #yourself) value.
	self waitUntil: [ ((self actorRowNamed: 'idle') at: 3) isNil ].
	control close.
	self assert: #terminated equals: actor state.
	self assert: actor == control reference.
	self should: [ actor send: #yourself ] raise: ActorUnavailable
]

{ #category : #tests }
ActorTest >> testActorClosedFollowsTheTransition [
	"ADR-018 I: close arrives at #actorClosed after Closing is linearized, the queue drained and
	the waiting senders woken, before it answers. The script holds the closing process there
	until an observer has looked: the idle actor has terminated already and refuses a send with
	ActorUnavailable while close has not answered. Released, the held close re-executes as a
	no-op and answers the control."
	| control actor seen script |
	control := Actor spawn: ActorTestRecorder with: (ActorSpec named: 'closedAfter').
	actor := control reference.
	(actor request: #yourself) value.
	self waitUntil: [ ((self actorRowNamed: 'closedAfter') at: 3) isNil ].
	seen := SharedStorage size: 2 initial: nil.
	script := ScheduleScript named: #observedBeforeCloseAnswers.
	script checkpoint: #actorClosed for: 'closer'.
	script checkpoint: #observed.
	script order: #observed before: #actorClosed.
	self runSchedule: script during: [ | observer answer |
		observer := [
			[ RuntimeDiagnostics processes anySatisfy: [ :row |
				(row at: 2) = 'closer' and: [ (row at: 4) == #waiting and: [ (row at: 5) == #checkpoint ] ] ] ]
					whileFalse: [ Processor yield ].
			seen at: 1 put: actor state.
			seen at: 2 put: ([ actor send: #note: with: #late. #accepted ] on: ActorUnavailable do: [ :e | e return: #unavailable ]).
			Checkpoint reach: #observed.
			#observed ] future.
		Processor activeProcess name: 'closer'.
		answer := control close.
		self assert: answer == control.
		self assert: #observed equals: observer value ].
	self assert: #terminated equals: (seen at: 1).
	self assert: #unavailable equals: (seen at: 2).
	self assert: #terminated equals: control state
]

{ #category : #tests }
ActorTest >> testClosingTurnsArrivalAtActorClosedIsRecorded [
	"ADR-018 I: a turn closing its own actor requests its own cancellation with the transition.
	Held at #actorClosed, it has that cancellation delivered at the hold, and its arrival is
	recorded all the same: the script completes, the turn ends there — it never logs #afterClose
	— and the actor terminates."
	| log actor script |
	log := self newLog.
	actor := self recorderOn: log named: 'closedTurn'.
	self settle: actor.
	script := ScheduleScript named: #closingTurnHeldAtActorClosed.
	script checkpoint: #actorClosed for: 'closedTurn'.
	script checkpoint: #afterTermination.
	script order: #afterTermination before: #actorClosed.
	self runSchedule: script during: [
		actor send: #closeSelf.
		self waitUntil: [ actor isTerminated ].
		Checkpoint reach: #afterTermination ].
	self assert: #(#closing) asArray equals: (self entriesOf: log) asArray.
	self should: [ actor send: #note: with: #late ] raise: ActorUnavailable
]

{ #category : #support }
ActorTest >> newEnvelope: aSymbol [
	"A transfer envelope: a sealed unit owned by the current process whose root holds aSymbol
	(TransferResult build:, §33.5)."
	^ TransferResult build: [ Array with: aSymbol ]
]

{ #category : #tests }
ActorTest >> testEnvelopeMovesItsUnitIntoTheActor [
	"ADR-017 B.4, §15.2 items 2–3: an accepted envelope's region becomes the actor's — the turn
	reads and changes it and may unseal it — and the sender loses its authority: a retained
	alias faults with OwnershipError."
	| log actor envelope root |
	log := self newLog.
	actor := self recorderOn: log named: 'receiving'.
	envelope := self newEnvelope: #payload.
	root := envelope root.
	self assert: #payload equals: (root at: 1).
	actor send: #receive: with: envelope.
	self settle: actor.
	self assert: #(#payload #changedByTheActor) asArray equals: (self entriesOf: log) asArray.
	self should: [ root at: 1 ] raise: OwnershipError.
	self should: [ envelope unit unseal ] raise: TransferStateError
]

{ #category : #support }
ActorTest >> foreignRoot [
	"A retained alias the current process may no longer read (sections 4.2, 14.1): the root —
	an Array of two elements — of a unit an envelope moved into an actor (ADR-017 B.4)."
	| actor envelope root |
	actor := self recorderOn: nil named: 'owningTheUnit'.
	envelope := TransferResult build: [ Array with: #secret with: #private ].
	root := envelope root.
	actor send: #receive: with: envelope.
	self settle: actor.
	^ root
]

{ #category : #tests }
ActorTest >> testSendArgumentsAreReadWithTheSendersAuthority [
	"send:withArguments: and request:withArguments: (A4.7 review fix): the arguments Array is
	read through the barrier with the sender's authority, so a retained alias into another
	actor's unit faults with OwnershipError before acceptance and nothing of its contents
	reaches the receiving actor."
	| log other root |
	log := self newLog.
	other := self recorderOn: log named: 'neverReading'.
	root := self foreignRoot.
	self should: [ other send: #receive:and: withArguments: root ] raise: OwnershipError.
	self should: [ other request: #receive:and: withArguments: root ] raise: OwnershipError.
	self settle: other.
	self assert: (self entriesOf: log) isEmpty
]

{ #category : #tests }
ActorTest >> testPerformArgumentsAreReadWithTheCallersAuthority [
	"Object >> perform:withArguments: (A4.7 review fix): the arguments come through the barrier,
	OwnershipError before the send."
	| root |
	root := self foreignRoot.
	self should: [ Array perform: #with:with: withArguments: root ] raise: OwnershipError.
	self assert: 2 equals: (Array perform: #with:with: withArguments: #(1 2)) size
]

{ #category : #tests }
ActorTest >> testBlockArgumentsAreReadWithTheCallersAuthority [
	"BlockClosure >> valueWithArguments: (A4.7 review fix): OwnershipError before the
	activation."
	| root |
	root := self foreignRoot.
	self should: [ [ :a :b | a ] valueWithArguments: root ] raise: OwnershipError.
	self assert: 1 equals: ([ :a :b | a ] valueWithArguments: #(1 2))
]

{ #category : #tests }
ActorTest >> testSafeCallableArgumentsAreReadWithTheCallersAuthority [
	"SafeCallable >> valueWithArguments: (A4.7 review fix): OwnershipError before the
	invocation."
	| root callable |
	root := self foreignRoot.
	callable := [ :a :b | a ] asSafeCallable.
	self should: [ callable valueWithArguments: root ] raise: OwnershipError.
	self assert: 1 equals: (callable valueWithArguments: #(1 2))
]

{ #category : #tests }
ActorTest >> testValueFieldsAreReadWithTheCallersAuthority [
	"ValueObject class >> fromFields: (A4.7 review fix): the fields come through the barrier, so
	no value is made of another actor's contents — OwnershipError before the allocation."
	| root |
	root := self foreignRoot.
	self should: [ Association fromFields: root ] raise: OwnershipError.
	self assert: 2 equals: (Association fromFields: #(1 2)) value
]

{ #category : #tests }
ActorTest >> testRequestsWithEnvelopesWhileOthersAllocate [
	"ADR-017 B.4 (A4.7 review fix): a request carrying an envelope is accepted inside a world
	stop, and leading the stop may wait for another worker's collection: the reply handle is
	read once the stop holds, so the message's record never keeps a moved handle
	(manytalk test --parallel with MANYTALK_GC_STRESS)."
	| actor busy results |
	actor := self recorderOn: nil named: 'envelopeRequests'.
	busy := (1 to: 4) collect: [ :i |
		[ | var sum |
		  sum := 0.
		  1 to: 2000 do: [ :k | sum := sum + (Array new: 8) size ].
		  sum ] future ].
	results := (1 to: 8) collect: [ :i | (actor request: #answerFrom: with: (self newEnvelope: i)) value ].
	self assert: (1 to: 8) asArray equals: results asArray.
	busy do: [ :each | self assert: 16000 equals: each value ]
]

{ #category : #tests }
ActorTest >> testEnvelopesAreAllOrNone [
	<conforms: 'F-34.3-559'>
	"§15.2, §34.3 'a message with two transfer arguments of which one fails validation: neither unit
	transferred and no message accepted': one of the two envelopes no longer seals its region, the
	second or the first. The message is refused before acceptance, and both units stay the
	sender's, which reads and writes them."
	| log actor good dissolved |
	log := self newLog.
	actor := self recorderOn: log named: 'allOrNone'.
	good := self newEnvelope: #kept.
	dissolved := self newEnvelope: #dissolved.
	dissolved unit unseal.
	self should: [ actor send: #receive:and: withArguments: (Array with: good with: dissolved) ] raise: TransferStateError.
	self should: [ actor send: #receive:and: withArguments: (Array with: dissolved with: good) ] raise: TransferStateError.
	self assert: good unit isSealed.
	dissolved root at: 1 put: #writtenByTheSender.
	self assert: #writtenByTheSender equals: (dissolved root at: 1).
	self should: [ actor send: #receive: with: good root ] raise: BoundaryViolation.
	self assert: #kept equals: (good root at: 1).
	good unit unseal.
	self settle: actor.
	self assert: (self entriesOf: log) isEmpty
]

{ #category : #tests }
ActorTest >> testFullMailboxRefusesAnEnvelopeWithoutTransfer [
	"C-6-007: a full rejecting mailbox refuses a send carrying a TransferResult with
	MailboxFull; nothing transfers — the sender still owns the region and can unseal the unit —
	and the ledger is as it was (Companion §3.2, §3.5)."
	| log flag actor envelope before |
	log := self newLog.
	flag := SharedStorage size: 1 initial: 0.
	actor := (self recorderOn: log named: 'fullForEnvelopes' capacity: 1 admission: #reject reporter: nil) reference.
	actor send: #holdUntil: with: flag.
	self waitUntil: [ (self entriesOf: log) includes: #holdStarted ].
	actor send: #note: with: #queued.
	envelope := self newEnvelope: #stays.
	before := self quiescentLedgerCounts.
	self should: [ actor send: #receive: with: envelope ] raise: MailboxFull.
	self assert: before equals: RuntimeDiagnostics ledgerCounts.
	self assert: #stays equals: (envelope root at: 1).
	envelope unit unseal.
	flag at: 1 put: 1.
	self waitUntil: [ (self entriesOf: log) includes: #queued ].
	self settle: actor.
	self assert: #(#holdStarted #holdEnded #queued) asArray equals: (self entriesOf: log) asArray
]

{ #category : #tests }
ActorTest >> testCancelledWaitingSenderTransfersNothing [
	"C-6-008 (transfer leg, cancellation first): a sender waiting with an envelope and cancelled
	before acceptance transfers nothing; the actor never receives the envelope."
	| log flag actor sender |
	log := self newLog.
	flag := SharedStorage size: 1 initial: 0.
	actor := (self recorderOn: log named: 'cancelledEnvelope' capacity: 1 admission: #wait reporter: nil) reference.
	actor send: #holdUntil: with: flag.
	self waitUntil: [ (self entriesOf: log) includes: #holdStarted ].
	actor send: #note: with: #queued.
	sender := Task execute: [
		Processor activeProcess name: 'envelopeSender'.
		actor send: #receive: with: (TransferResult build: [ Array with: #never ]).
		#sent ].
	self waitUntil: [ self isProcessNamed: 'envelopeSender' waitingOn: #mailbox ].
	sender cancel.
	self assert: sender awaitOutcome isCancelled.
	flag at: 1 put: 1.
	self waitUntil: [ (self entriesOf: log) includes: #queued ].
	self settle: actor.
	self assert: #(#holdStarted #holdEnded #queued) asArray equals: (self entriesOf: log) asArray
]

{ #category : #tests }
ActorTest >> testClosingLeavesWaitingEnvelopesWithTheirSenders [
	"C-6-009 (transfer leg): senders waiting with envelopes when the actor closes learn
	ActorUnavailable and keep their units — nothing transfers (Companion §3.7)."
	| log flag control actor waiter |
	log := self newLog.
	flag := SharedStorage size: 1 initial: 0.
	control := self recorderOn: log named: 'closingEnvelopes' capacity: 1 admission: #wait reporter: nil.
	actor := control reference.
	actor send: #holdUntil: with: flag.
	self waitUntil: [ (self entriesOf: log) includes: #holdStarted ].
	actor send: #note: with: #queued.
	waiter := Task execute: [ | envelope |
		Processor activeProcess name: 'closedEnvelopeSender'.
		envelope := TransferResult build: [ Array with: #keptBySender ].
		[ actor send: #receive: with: envelope. #transferred ]
			on: ActorUnavailable
			do: [ :e | envelope unit unseal. e return: (envelope root at: 1) ] ].
	self waitUntil: [ self isProcessNamed: 'closedEnvelopeSender' waitingOn: #mailbox ].
	control close.
	self assert: #keptBySender equals: waiter value.
	self waitUntil: [ actor isTerminated ]
]

{ #category : #tests }
ActorTest >> testTransferReplyMovesThroughTheReceiver [
	"§15.5, ADR-017 D.1: a request in transfer mode publishes the turn's TransferResult into
	escrow for the requester's receiver; the requester claims it and owns it; the reply future
	completes with nil."
	| actor receiver task root |
	actor := self recorderOn: nil named: 'replyingByTransfer'.
	receiver := TransferReceiver new.
	task := actor request: #buildReply withArguments: #() transferTo: receiver.
	root := receiver claim.
	self assert: #builtByTheActor equals: (root at: 1).
	root at: 1 put: #ownedByTheRequester.
	self assert: #ownedByTheRequester equals: (root at: 1).
	self assert: task value isNil.
	self assert: receiver isClaimed.
	self should: [ actor request: #buildReply withArguments: #() transferTo: receiver ] raise: TransferStateError
]

{ #category : #tests }
ActorTest >> testCoordinatorKeepsNoAuthorityOverWhatItTransferred [
	"F-34.3-116 (retained alias): a coordinator created in a turn that sends a unit to an actor
	keeps no authority over it — its retained alias faults with OwnershipError — and the
	receiving actor owns the unit."
	| log reports coordinatorHome receiving |
	log := self newLog.
	reports := self newLog.
	coordinatorHome := self recorderOn: reports named: 'coordinatorHome'.
	receiving := self recorderOn: log named: 'receivingFromCoordinator'.
	coordinatorHome send: #coordinateTransferTo: with: receiving.
	self waitUntil: [ (self entriesOf: reports) includes: #ownershipError ].
	self settle: receiving.
	self assert: #(#fromCoordinator #changedByTheActor) asArray equals: (self entriesOf: log) asArray.
	self assert: #(#coordinated #ownershipError) asArray equals: (self entriesOf: reports) asArray
]
