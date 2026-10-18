"The actor protocol of Kernel-Actors (ADR-017 I, L; spec §13–15): spawning, one-way sends in
acceptance order, a fresh process per turn, exclusion that survives waits, requests, reporting.
The behaviours are ActorTestRecorder actors that log what their turns do into a SharedStorage
(cell 1 the count), so a test reads the order of turns without asking the actor. The rows of
the stage-3 plan are WS-D3's Conformance-Actors (round 2); the tests here are the first versions
of F-34.3-007, F-34.3-113 and F-34.3-115 and run under both executors (manytalk test and manytalk
test --parallel): a test that must see a turn waiting polls RuntimeDiagnostics processes."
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
	self assert: #(#one #two #three) equals: (self entriesOf: log) asArray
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
	self assert: #(#waitStarted #waitEnded #second) equals: (self entriesOf: log) asArray
]

{ #category : #tests }
ActorTest >> testTurnParkedOnARequestKeepsExclusion [
	"F-34.3-113 (first version): a turn parked on a request to another actor keeps its actor's
	exclusion until the request completes and the turn ends."
	| log flag asker busy |
	log := self newLog.
	flag := SharedStorage size: 1 initial: 0.
	asker := self recorderOn: log named: 'asker'.
	busy := self recorderOn: nil named: 'busy'.
	busy send: #holdUntil: with: flag.
	asker send: #ask: with: busy.
	asker send: #note: with: #later.
	self waitUntil: [ self isProcessNamed: 'asker' waitingOn: #future ].
	self deny: ((self entriesOf: log) includes: #later).
	flag at: 1 put: 1.
	(asker request: #yourself) value.
	self assert: #(#askStarted #askEnded #later) equals: (self entriesOf: log) asArray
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
	self assert: #(#handlerTurnEnded #laterStarted #default #unbound) equals: (self entriesOf: log) asArray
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
	self assert: #(#failed #fail) equals: (self entriesOf: reports) asArray.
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
	self assert: #(#holdStarted #holdEnded #kept) equals: (self entriesOf: log) asArray.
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
	self assert: #(#holdStarted #after) equals: (self entriesOf: log) asArray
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
	self assert: #(#holdStarted #holdEnded #requested) equals: (self entriesOf: log) asArray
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
	self assert: #(#relayStarted) equals: (self entriesOf: logA) asArray.
	self assert: #(#askStarted) equals: (self entriesOf: logB) asArray.
	task cancel.
	self assert: task awaitOutcome isCancelled.
	self settle: b.
	self assert: #(#askStarted #askEnded) equals: (self entriesOf: logB) asArray.
	self assert: #(#relayStarted) equals: (self entriesOf: logA) asArray.
	self assert: #accepting equals: a state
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
	self assert: #(#coordinationStarted #coordinationTurnEnded #coordinated #succeeded) equals: (self entriesOf: log) asArray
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

{ #category : #tests }
ActorTest >> testRejectingMailboxRefusesWhenFull [
	"C-6-007 (without a transfer, A4.4 adds it): a full rejecting mailbox signals MailboxFull
	before acceptance — nothing is accepted, the ledger is as it was — and admits again once a
	queued message's turn started (Companion §3.1–3.2)."
	| log flag recorder before |
	log := self newLog.
	flag := SharedStorage size: 1 initial: 0.
	recorder := (self recorderOn: log named: 'rejecting' capacity: 1 admission: #reject reporter: nil) reference.
	recorder send: #holdUntil: with: flag.
	self waitUntil: [ (self entriesOf: log) includes: #holdStarted ].
	recorder send: #note: with: #queued.
	before := self childCount.
	self should: [ recorder send: #note: with: #refused ] raise: MailboxFull.
	self should: [ recorder request: #note: with: #refused ] raise: MailboxFull.
	self assert: before equals: self childCount.
	flag at: 1 put: 1.
	self waitUntil: [ (self entriesOf: log) includes: #queued ].
	self settle: recorder.
	recorder send: #note: with: #admitted.
	self settle: recorder.
	self assert: #(#holdStarted #holdEnded #queued #admitted) equals: (self entriesOf: log) asArray
]

{ #category : #tests }
ActorTest >> testWaitingSendersAreAdmittedInOrder [
	"Companion §3.3–3.6, ADR-017 B.5: senders to a full waiting mailbox wait without holding a
	worker or a record and are admitted in the order they began to wait, each through a slot
	handed to it."
	| log flag recorder first second |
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
	flag at: 1 put: 1.
	self assert: #sent equals: first value.
	self assert: #sent equals: second value.
	self settle: recorder.
	self assert: #(#holdStarted #holdEnded #queued #first #second) equals: (self entriesOf: log) asArray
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
	before := self childCount.
	sender := Task execute: [ Processor activeProcess name: 'waitingSender'. recorder request: #note: with: #never. #sent ].
	self waitUntil: [ self isProcessNamed: 'waitingSender' waitingOn: #mailbox ].
	sender cancel.
	self assert: sender awaitOutcome isCancelled.
	self assert: before equals: self childCount.
	flag at: 1 put: 1.
	self settle: recorder.
	self assert: #(#holdStarted #holdEnded #queued) equals: (self entriesOf: log) asArray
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
	self assert: #(#holdStarted #holdEnded #queued #accepted) equals: (self entriesOf: log) asArray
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
	self assert: #(#holdStarted) equals: (self entriesOf: log) asArray.
	(collector request: #yourself) value.
	self assert: #(#discarded #note:) equals: (self entriesOf: reports) asArray.
	self should: [ actor send: #note: with: #late ] raise: ActorUnavailable.
	control close.
	self assert: #terminated equals: control state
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
	self assert: #(#closing) equals: (self entriesOf: log) asArray.
	self should: [ actor request: #yourself ] raise: ActorUnavailable
]

{ #category : #tests }
ActorTest >> testClosingAnIdleActorTerminatesAtOnce [
	"§15.7 step 7: with no active turn, termination is established at the transition; the
	identity stays valid (§15.8)."
	| control actor |
	control := Actor spawn: ActorTestRecorder with: (ActorSpec named: 'idle').
	actor := control reference.
	(actor request: #yourself) value.
	control close.
	self assert: #terminated equals: actor state.
	self assert: actor == control reference.
	self should: [ actor send: #yourself ] raise: ActorUnavailable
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
	self assert: #(#payload #changedByTheActor) equals: (self entriesOf: log) asArray.
	self should: [ root at: 1 ] raise: OwnershipError.
	self should: [ envelope unit unseal ] raise: TransferStateError
]

{ #category : #tests }
ActorTest >> testEnvelopesAreAllOrNone [
	"§15.2: multiple transfers are all-or-none — a message whose second envelope no longer
	seals its region is refused before acceptance, and the first stays the sender's."
	| log actor good dissolved |
	log := self newLog.
	actor := self recorderOn: log named: 'allOrNone'.
	good := self newEnvelope: #kept.
	dissolved := self newEnvelope: #dissolved.
	dissolved unit unseal.
	self should: [ actor send: #receive:and: withArguments: (Array with: good with: dissolved) ] raise: TransferStateError.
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
	before := RuntimeDiagnostics ledgerCounts.
	self should: [ actor send: #receive: with: envelope ] raise: MailboxFull.
	self assert: before equals: RuntimeDiagnostics ledgerCounts.
	self assert: #stays equals: (envelope root at: 1).
	envelope unit unseal.
	flag at: 1 put: 1.
	self waitUntil: [ (self entriesOf: log) includes: #queued ].
	self settle: actor.
	self assert: #(#holdStarted #holdEnded #queued) equals: (self entriesOf: log) asArray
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
	self assert: #(#holdStarted #holdEnded #queued) equals: (self entriesOf: log) asArray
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
	self assert: #(#fromCoordinator #changedByTheActor) equals: (self entriesOf: log) asArray.
	self assert: #(#coordinated #ownershipError) equals: (self entriesOf: reports) asArray
]
