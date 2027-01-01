"Mailbox capacity, admission waiting and closing (Companion §3, §6; spec §15.1–15.2, §15.7–15.8;
ADR-017 B.2–B.5, E.2). Capacity counts accepted messages whose turns have not started; a full
rejecting mailbox refuses a send with MailboxFull before acceptance, a full waiting mailbox parks
the sender — no record, no reservation, no transfer — until a slot is handed to it. Every sender
here carries a unit (a TransferArgument): whatever happens before acceptance leaves
the unit with the sender, acceptance moves it into the actor.

- C-6-007 ('mailbox-full rejection without transfer'): a full rejecting mailbox of capacity 1
  refuses a one-way send and a request carrying an envelope; the ledger and the actor are as
  they were, and the sender still owns the unit: sealed, readable, and writable once unsealed.
- C-6-008 ('cancellation racing with waiting-send acceptance'), one method per order. A sender
  waits for capacity; a slot is handed to it and it is woken to complete its acceptance.
  Cancellation first: the script holds the woken sender at #actorSendBeforeAcceptance while it
  is cancelled — the send stays unaccepted, the unit stays the sender's, the handed slot goes
  back, no record is left. Acceptance first: the script holds the sender at #actorAccepted,
  after the acceptance established the request and moved the unit, while it is cancelled — the
  cancellation is delivered to the sender afterwards, and the accepted message still runs.
- F-34.3-556: the same two events with neither order scripted end the send in one of the two ways.
- C-6-009 ('actor closing while senders await capacity'): one sender holds a handed slot,
  held by the script right before acceptance until the closing has passed #actorClosed (the
  runtime's checkpoint after the transition, ADR-018 I), another is parked on the full mailbox,
  when the actor closes (#actorClosing): both learn ActorUnavailable and keep their units, the queued
  request fails with ActorTerminated, the queued one-way message is reported #discarded, the
  active turn is cancelled and the actor terminates. A companion closes from the actor's own
  turn while both senders are parked.

- §4.20.4: the receiver that a turn created ends with that turn, and requests in transfer mode end
  cancelled when the process that sent them ends without a claim.

- F-34.3-570 ('a request that carries an accepted transfer being cancelled before its turn
  starts'; §15.6, §15.11.5): the queued request is withdrawn, but its unit stays the actor's. The
  unit is one the actor handed out before, keeping an alias to its root: the alias faults while
  the sender owns the unit, and serves the actor's turns again after the withdrawal.

A mailbox spawned without a capacity declaration is bounded by the published default capacity
(Actor defaultMailboxCapacity) and admits by rejecting; #unbounded declares a mailbox bounded by
the runtime's admission capacity alone (Foundation §15.10, Companion §3.1; slice A14).

Both executors run every test."
Class {
	#name : #ActorMailboxTest,
	#superclass : #ConformanceActorCase,
	#category : 'Conformance-Actors'
}

{ #category : #support }
ActorMailboxTest >> sendingTask: aRole to: anActorReference keeping: aSymbol request: aBoolean [
	"A task named aRole that builds an envelope holding aSymbol and sends it to
	anActorReference (a request when aBoolean, else one-way); refused with ActorUnavailable, it
	unseals its unit and answers what the root holds, which proves the unit is still its own."
	^ Task execute: [ | envelope |
		Processor activeProcess name: aRole.
		envelope := ConformanceActorCase argumentFor: [ Array with: aSymbol ].
		[ aBoolean
			ifTrue: [ (anActorReference request: #receive: with: envelope) value ]
			ifFalse: [ anActorReference send: #receive: with: envelope ].
		  #transferred ]
			on: ActorUnavailable
			do: [ :e | envelope unit unseal. e return: (envelope root at: 1) ] ]
]

{ #category : #tests }
ActorMailboxTest >> testAMailboxWithoutADeclarationIsBoundedByTheDefault [
	<conforms: 'C-6-017'>
	| log flag bounded unbounded capacity |
	"Foundation §15.10, Companion §3.1 (slice A14): a mailbox spawned without a capacity declaration
	is bounded by the published default capacity and admits by rejecting. While one turn holds,
	the default number of messages is accepted and the next send is MailboxFull before
	acceptance; a mailbox declared #unbounded accepts it."
	capacity := Actor defaultMailboxCapacity.
	self assert: capacity > 0.
	log := self newLog.
	flag := self newFlag.
	bounded := (self spawn: 'defaultBound' log: log capacity: nil admission: nil reporter: nil) reference.
	unbounded := (self spawn: 'declaredUnbounded' log: self newLog capacity: #unbounded admission: nil reporter: nil) reference.
	self settle: bounded.
	self settle: unbounded.
	bounded send: #holdUntil: with: flag.
	unbounded send: #holdUntil: with: flag.
	self waitUntil: [ (self entriesOf: log) includes: #holdStarted ].
	capacity timesRepeat: [ bounded send: #yourself. unbounded send: #yourself ].
	self should: [ bounded send: #yourself ] raise: MailboxFull.
	unbounded send: #yourself.
	flag at: 1 put: 1.
	"Until the queued turns have run, a request to the full mailbox would be refused as well."
	self waitUntil: [ ((self rowOf: bounded) at: 4) = 0 ].
	self settle: bounded.
	self settle: unbounded
]

{ #category : #tests }
ActorMailboxTest >> testFullRejectingMailboxRefusesAnEnvelopeWithoutTransfer [
	<conforms: 'C-6-007'>
	| log flag actor envelope before row |
	"Companion §3.1–3.2, §3.5; §15.2: the active turn does not count, the queued message fills the
	capacity of 1. Sending an envelope — one-way or as a request — signals MailboxFull before
	acceptance: the ledger counts and the actor's record are unchanged, and nothing transferred:
	the unit is still sealed and the sender's, which reads it, unseals it and writes its root."
	log := self newLog.
	flag := self newFlag.
	actor := (self spawn: 'rejecting007' log: log capacity: 1 admission: #reject reporter: nil) reference.
	self settle: actor.
	actor send: #holdUntil: with: flag.
	self waitUntil: [ (self entriesOf: log) includes: #holdStarted ].
	actor send: #note: with: #queued.
	envelope := self newEnvelope: #stays.
	before := self quiescentLedgerCounts.
	row := self rowOf: actor.
	self should: [ actor send: #receive: with: envelope ] raise: MailboxFull.
	self should: [ actor request: #receive: with: envelope ] raise: MailboxFull.
	self assert: before equals: RuntimeDiagnostics ledgerCounts.
	self assert: row equals: (self rowOf: actor).
	self assert: envelope unit isSealed.
	self assert: #stays equals: (envelope root at: 1).
	envelope unit unseal.
	envelope root at: 1 put: #changedBySender.
	self assert: #changedBySender equals: (envelope root at: 1).
	flag at: 1 put: 1.
	self waitUntil: [ (self entriesOf: log) includes: #queued ].
	self settle: actor.
	self assert: #(#holdStarted #holdEnded #queued) asArray equals: (self entriesOf: log)
]

{ #category : #tests }
ActorMailboxTest >> testCancellationBeforeAcceptanceLeavesTheWaitingSendUnaccepted [
	<conforms: 'C-6-008'>
	<conforms: 'F-34.3-554'>
	| log flag kept actor base script row |
	"Companion §3.3–3.4, order 'cancellation first': the sender waits on the full waiting
	mailbox; the busy turn ends, the queued message starts and its slot is handed to the sender,
	which is woken and re-executes its send — the script holds it at #actorSendBeforeAcceptance,
	the step right before acceptance. Its cancellation is delivered there: the send stays
	unaccepted, the envelope's unit stays the sender's (its ensure: block still reads the root),
	the handed slot is released (no pending sender, a new send is admitted at once), the actor
	never sees the message and no record is left behind."
	log := self newLog.
	flag := self newFlag.
	kept := SharedStorage size: 1 initial: nil.
	actor := (self spawn: 'cancelFirst008' log: log capacity: 1 admission: #wait reporter: nil) reference.
	self settle: actor.
	base := self quiescentLedgerCounts at: 1.
	actor send: #holdUntil: with: flag.
	self waitUntil: [ (self entriesOf: log) includes: #holdStarted ].
	actor send: #note: with: #queued.
	script := ScheduleScript named: #cancelBeforeWaitingSendAcceptance.
	script checkpoint: #actorSendBeforeAcceptance for: 'sender008a'.
	script checkpoint: #cancelRequested.
	script order: #cancelRequested before: #actorSendBeforeAcceptance.
	self runSchedule: script during: [ | sender |
		sender := Task execute: [ | envelope |
			Processor activeProcess name: 'sender008a'.
			envelope := ConformanceActorCase argumentFor: [ Array with: #keptBySender ].
			[ actor request: #receive: with: envelope ] ensure: [ kept at: 1 put: (envelope root at: 1) ] ].
		self waitUntil: [ self isProcessNamed: 'sender008a' waitingOn: #mailbox ].
		flag at: 1 put: 1.
		self waitUntil: [ self isProcessNamed: 'sender008a' waitingOn: #checkpoint ].
		sender cancel.
		Checkpoint reach: #cancelRequested.
		self assert: sender awaitOutcome isCancelled ].
	self assert: #keptBySender equals: (kept at: 1).
	self waitUntil: [ (self entriesOf: log) includes: #queued ].
	row := self rowOf: actor.
	self assert: 0 equals: (row at: 6).
	self assert: 0 equals: (row at: 4).
	actor send: #note: with: #admitted.
	self settle: actor.
	self assert: #(#holdStarted #holdEnded #queued #admitted) asArray equals: (self entriesOf: log).
	self waitUntil: [ self childCount = base ]
]

{ #category : #tests }
ActorMailboxTest >> testAcceptanceBeforeCancellationKeepsTheAcceptedMessage [
	<conforms: 'C-6-008'>
	<conforms: 'F-34.3-555'>
	| log flag kept actor base script |
	"Companion §3.4, order 'acceptance first': the woken sender's acceptance completes — the
	request is established with its reply handle and the envelope's unit moves into the actor —
	and the script holds the sender at #actorAccepted, the façade's first step after the
	primitive answered. Its cancellation is delivered there, after acceptance: the sender unwinds
	(its ensure: block finds its alias into the unit faulting), and the cancellation of the sender
	neither withdraws the accepted message nor reverses its transfer — the message runs and the
	actor's turn reads the unit."
	log := self newLog.
	flag := self newFlag.
	kept := SharedStorage size: 1 initial: nil.
	actor := (self spawn: 'acceptFirst008' log: log capacity: 1 admission: #wait reporter: nil) reference.
	self settle: actor.
	base := self quiescentLedgerCounts at: 1.
	actor send: #holdUntil: with: flag.
	self waitUntil: [ (self entriesOf: log) includes: #holdStarted ].
	actor send: #note: with: #queued.
	script := ScheduleScript named: #acceptWaitingSendBeforeCancellation.
	script checkpoint: #actorAccepted for: 'sender008b'.
	script checkpoint: #cancelRequested.
	script order: #cancelRequested before: #actorAccepted.
	self runSchedule: script during: [ | sender |
		sender := Task execute: [ | envelope |
			Processor activeProcess name: 'sender008b'.
			envelope := ConformanceActorCase argumentFor: [ Array with: #keptBySender ].
			[ actor request: #receive: with: envelope ]
				ensure: [ kept at: 1 put: ([ envelope root at: 1 ] on: OwnershipError do: [ :e | e return: #movedToTheActor ]) ] ].
		self waitUntil: [ self isProcessNamed: 'sender008b' waitingOn: #mailbox ].
		flag at: 1 put: 1.
		self waitUntil: [ self isProcessNamed: 'sender008b' waitingOn: #checkpoint ].
		self assert: 0 equals: ((self rowOf: actor) at: 6).
		sender cancel.
		Checkpoint reach: #cancelRequested.
		self assert: sender awaitOutcome isCancelled ].
	self assert: #movedToTheActor equals: (kept at: 1).
	self waitUntil: [ (self entriesOf: log) includes: #changedByTheActor ].
	self settle: actor.
	self assert: #(#holdStarted #holdEnded #queued #keptBySender #changedByTheActor) asArray equals: (self entriesOf: log).
	self waitUntil: [ self childCount = base ]
]

{ #category : #support }
ActorMailboxTest >> assertNoAccessTo: aRoot of: aUnit [
	"The running process neither reads nor writes aRoot, and can neither dissolve aUnit nor offer
	it again."
	self should: [ aRoot at: 1 ] raise: OwnershipError.
	self should: [ aRoot at: 1 put: #changedByTheSender ] raise: OwnershipError.
	self should: [ aUnit unseal ] raise: OwnershipError.
	self should: [ TransferResult root: aRoot unit: aUnit ] raise: OwnershipError
]

{ #category : #tests }
ActorMailboxTest >> testAReceiverEndsWithTheTurnThatCreatedIt [
	"§4.20.4, §4.18.1: a receiver that a turn creates belongs to the process of that turn. The turn
	ends without a claim: the endpoint is abandoned and its producer cancelled, and the actor goes
	on with its next message."
	| log actor cells |
	log := self newLog.
	cells := SharedStorage size: 2 initial: nil.
	actor := self spawn: 'receiving' log: log.
	actor send: #startProducerInto: with: cells.
	self settle: actor.
	self assert: #abandoned equals: (cells at: 1) state.
	self assert: (cells at: 2) awaitOutcome isCancelled.
	self assert: #(#turnEnds) asArray equals: (self entriesOf: log)
]

{ #category : #tests }
ActorMailboxTest >> testARequestInTransferModeIsCancelledWithItsReceivingProcess [
	"§4.20.4, §15.6: a process has sent two requests in transfer mode and ends without a claim. Both
	endpoints are abandoned. The turn that runs is cancelled at its wait. Its cleanup block goes on
	until the test lets it end, long after the process has ended, so the second request is asked to
	cancel before its turn could start: it ends cancelled and does nothing. The actor goes on."
	| log flag actor cells sender |
	log := self newLog.
	flag := self newFlag.
	cells := SharedStorage size: 4 initial: nil.
	actor := self spawn: 'producing' log: log.
	sender := [
		| running queued |
		running := TransferReceiver new.
		queued := TransferReceiver new.
		cells at: 1 put: running.
		cells at: 2 put: (actor request: #handOutWithCleanupUntil: withArguments: { flag } transferTo: running) observation.
		cells at: 3 put: queued.
		cells at: 4 put: (actor request: #handOutNotingItsUnit withArguments: #() transferTo: queued) observation.
		[ (log at: 1) = 0 ] whileTrue: [ Processor yield ].
		#gone ] future.
	self assert: #gone equals: sender value.
	self assert: #abandoned equals: (cells at: 1) state.
	self assert: #abandoned equals: (cells at: 3) state.
	self assert: (cells at: 2) isPending.
	flag at: 1 put: 1.
	self assert: (cells at: 2) awaitOutcome isCancelled.
	self assert: (cells at: 4) awaitOutcome isCancelled.
	self settle: actor.
	self assert: #(#handOutStarted #handOutCleanedUp) asArray equals: (self entriesOf: log)
]

{ #category : #tests }
ActorMailboxTest >> testCancellingAQueuedRequestLeavesItsUnitWithTheActor [
	<conforms: 'F-34.3-570'>
	| log flag actor receiver task root unit withdrawn |
	"§15.6, §15.11.5: the test claims a unit the actor built, and offers it back in a request that
	is accepted behind a running turn: from the acceptance on the sender has no access. Cancelled
	before its turn starts, the request is withdrawn — the queue is empty, no turn receives the
	envelope — and the transfer stands: the sender is still without access, and later turns of the
	actor read the root through the alias they kept, dissolve the unit and change it."
	log := self newLog.
	flag := self newFlag.
	actor := self spawn: 'withdrawn570' log: log.
	receiver := TransferReceiver new.
	task := actor request: #handOutNotingItsUnit withArguments: #() transferTo: receiver.
	root := receiver claim.
	task value.
	unit := (self entriesOf: log) first.
	self assert: #builtByTheActor equals: (root at: 1).
	self assert: #ownershipError equals: (actor request: #touchRetained) value.
	actor send: #holdUntil: with: flag.
	self waitUntil: [ (self entriesOf: log) includes: #holdStarted ].
	withdrawn := actor request: #receive: with: (TransferArgument root: root unit: unit).
	self assert: 1 equals: ((self rowOf: actor) at: 4).
	self assertNoAccessTo: root of: unit.
	withdrawn cancel.
	self assert: withdrawn awaitOutcome isCancelled.
	self assert: 0 equals: ((self rowOf: actor) at: 4).
	self assertNoAccessTo: root of: unit.
	flag at: 1 put: 1.
	self settle: actor.
	self assert: { unit. #holdStarted. #holdEnded } equals: (self entriesOf: log).
	self assert: unit isSealed.
	self assert: #readable equals: (actor request: #touchRetained) value.
	self assert: #changedByTheActor equals: (actor request: #dissolveRetained: with: unit) value.
	self deny: unit isSealed.
	self should: [ root at: 1 ] raise: OwnershipError
]

{ #category : #tests }
ActorMailboxTest >> testClosingWhileSendersAwaitCapacity [
	<conforms: 'C-6-009'>
	| log reports first second collector control actor base request firstWaiter secondWaiter script |
	"Companion §3.7, §15.7: capacity 3, all queued (a holding one-way message, a request, a
	one-way note) behind the active turn; two senders with envelopes wait. The active turn ends,
	the holding message starts and its slot is handed to the first sender, which the script holds
	right before acceptance (#actorSendBeforeAcceptance); the second stays parked on the mailbox.
	The spawner closes the actor (#actorClosing, before the transition) and the script releases
	the first sender at #actorClosed, the runtime's checkpoint after it (ADR-018 I): the
	transition to closing prevents every unaccepted send from being accepted, so both senders
	learn ActorUnavailable and keep their units. The queued request fails with ActorTerminated,
	the queued one-way note is reported #discarded, the running turn is cancelled, the actor
	terminates and keeps refusing sends; no record is left."
	log := self newLog.
	reports := self newLog.
	first := self newFlag.
	second := self newFlag.
	collector := self spawn: 'reports009' log: reports.
	control := self spawn: 'closing009' log: log capacity: 3 admission: #wait reporter: collector.
	actor := control reference.
	self settle: actor.
	self settle: collector.
	base := self quiescentLedgerCounts at: 1.
	actor send: #holdUntil: with: first.
	self waitUntil: [ (self entriesOf: log) includes: #holdStarted ].
	actor send: #holdUntil: with: second.
	request := actor request: #note: with: #queuedRequest.
	actor send: #note: with: #queuedSend.
	firstWaiter := self sendingTask: 'waiter009a' to: actor keeping: #keptByFirst request: false.
	self waitUntil: [ self isProcessNamed: 'waiter009a' waitingOn: #mailbox ].
	secondWaiter := self sendingTask: 'waiter009b' to: actor keeping: #keptBySecond request: true.
	self waitUntil: [ self isProcessNamed: 'waiter009b' waitingOn: #mailbox ].
	script := ScheduleScript named: #closeWhileSendersAwaitCapacity.
	script checkpoint: #actorSendBeforeAcceptance for: 'waiter009a'.
	script checkpoint: #actorClosing.
	script checkpoint: #actorClosed.
	script order: #actorClosing before: #actorClosed.
	script order: #actorClosed before: #actorSendBeforeAcceptance.
	self runSchedule: script during: [ | var row |
		first at: 1 put: 1.
		self waitUntil: [ self isProcessNamed: 'waiter009a' waitingOn: #checkpoint ].
		"The holding turn has started (its slot went to the first sender), but under the parallel
		executor its process may not have reached its first send yet: closing would then cancel it
		there, before it logs #holdStarted (about one seed in 1600 on fd163e2). Wait until it runs
		its loop, so that closing cancels a running turn, as the scenario says."
		self waitUntil: [ (self entriesOf: log) size = 3 ].
		self waitUntil: [ row := self rowOf: actor. (row at: 6) = 2 ].
		self assert: #(#accepting) asArray equals: (row copyFrom: 2 to: 2).
		self assert: #(2 3 2) asArray equals: (row copyFrom: 4 to: 6).
		control close.
		self deny: actor isAccepting ].
	self assert: #keptByFirst equals: firstWaiter observation value.
	self assert: #keptBySecond equals: secondWaiter observation value.
	self should: [ request value ] raise: ActorTerminated.
	self assert: #ActorTerminated equals: request awaitOutcome failureDescription tag.
	self waitUntil: [ actor isTerminated ].
	self settle: collector.
	self assert: #(#discarded #note:) asArray equals: (self entriesOf: reports).
	self assert: #(#holdStarted #holdEnded #holdStarted) asArray equals: (self entriesOf: log).
	self should: [ actor send: #note: with: #late ] raise: ActorUnavailable.
	control close.
	self assert: #terminated equals: control state.
	self waitUntil: [ self childCount = base ]
]

{ #category : #tests }
ActorMailboxTest >> testActorClosingItselfAnswersEveryWaitingSender [
	<conforms: 'C-6-009'>
	| log reports flag collector actor base request firstWaiter secondWaiter |
	"Companion §3.7, §15.7, the authorized termination request coming from the actor's own turn
	(Actor currentControl close; ADR-017 E.2): with two senders parked on the full mailbox, the
	running turn closes its actor. Both senders learn ActorUnavailable and keep their units, the
	queued request fails with ActorTerminated, the queued one-way note is reported #discarded,
	and the actor terminates when the closing turn ends."
	log := self newLog.
	reports := self newLog.
	flag := self newFlag.
	collector := self spawn: 'reports009b' log: reports.
	actor := (self spawn: 'selfClosing009' log: log capacity: 2 admission: #wait reporter: collector) reference.
	self settle: actor.
	self settle: collector.
	base := self quiescentLedgerCounts at: 1.
	actor send: #closeWhen: with: flag.
	self waitUntil: [ (self entriesOf: log) includes: #holdStarted ].
	request := actor request: #note: with: #queuedRequest.
	actor send: #note: with: #queuedSend.
	firstWaiter := self sendingTask: 'waiter009c' to: actor keeping: #keptByFirst request: false.
	secondWaiter := self sendingTask: 'waiter009d' to: actor keeping: #keptBySecond request: true.
	self waitUntil: [ (self isProcessNamed: 'waiter009c' waitingOn: #mailbox) and: [ self isProcessNamed: 'waiter009d' waitingOn: #mailbox ] ].
	self waitForPendingSenders: 2 of: actor.
	flag at: 1 put: 1.
	self assert: #keptByFirst equals: firstWaiter observation value.
	self assert: #keptBySecond equals: secondWaiter observation value.
	self should: [ request value ] raise: ActorTerminated.
	self waitUntil: [ actor isTerminated ].
	self settle: collector.
	self assert: #(#discarded #note:) asArray equals: (self entriesOf: reports).
	self assert: #(#holdStarted #holdEnded) asArray equals: (self entriesOf: log).
	self should: [ actor send: #note: with: #late ] raise: ActorUnavailable.
	self waitUntil: [ self childCount = base ]
]

{ #category : #scenarios }
ActorMailboxTest >> raceAnAcceptanceWithACancellationAt: aSymbol [
	"One round of F-34.3-556: a sender waits for capacity with an envelope. The turn that keeps it
	waiting is let go, and the sender is cancelled once the log holds aSymbol: #holdEnded, before the
	slot falls free, or #queued, after it has been handed to the sender."
	| log flag kept actor accepted envelopeEntry sender |
	log := self newLog.
	flag := self newFlag.
	kept := SharedStorage size: 1 initial: nil.
	actor := (self spawn: 'race556' log: log capacity: 1 admission: #wait reporter: nil) reference.
	self settle: actor.
	actor send: #holdUntil: with: flag.
	self waitUntil: [ (self entriesOf: log) includes: #holdStarted ].
	actor send: #note: with: #queued.
	sender := Task execute: [ | envelope |
		Processor activeProcess name: 'sender556'.
		envelope := ConformanceActorCase argumentFor: [ Array with: #keptBySender ].
		[ actor request: #receive: with: envelope. [ true ] whileTrue: [ Processor yield ] ]
			ensure: [ kept at: 1 put: ([ envelope root at: 1 ] on: OwnershipError do: [ :e | e return: #movedToTheActor ]) ] ].
	self waitUntil: [ self isProcessNamed: 'sender556' waitingOn: #mailbox ].
	flag at: 1 put: 1.
	self waitUntil: [ (self entriesOf: log) includes: aSymbol ].
	sender cancel.
	self assert: sender awaitOutcome isCancelled.
	self waitUntil: [ (self entriesOf: log) includes: #queued ].
	self settle: actor.
	accepted := (kept at: 1) == #movedToTheActor.
	accepted ifFalse: [ self assert: #keptBySender equals: (kept at: 1) ].
	envelopeEntry := accepted ifTrue: [ #(#keptBySender #changedByTheActor) ] ifFalse: [ #() ].
	self assert: #(#holdStarted #holdEnded #queued) , envelopeEntry equals: (self entriesOf: log).
	self assert: 0 equals: ((self rowOf: actor) at: 8)
]

{ #category : #tests }
ActorMailboxTest >> testAcceptanceAndCancellationRace [
	<conforms: 'F-34.3-556'>
	"§34.3 'cancellation racing that acceptance ending the send in exactly one of those two ways':
	C-6-008's sender, with neither order scripted. It is cancelled as the slot that it waits for
	falls free, and the executor and its seed decide which comes first. Either the send was not
	accepted: the unit is the sender's and the message never runs. Or it was: the unit has gone, and
	the message runs once, with it. The sender ends as cancelled in both."
	#(#holdEnded #queued) do: [ :mark | self raceAnAcceptanceWithACancellationAt: mark ]
]
