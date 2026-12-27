"I am the shareable identity of one actor (spec §13, §15.8; ADR-017 A.1, B): every holder holds
the same object, so == is actor identity, and I stay valid after the actor terminated. I am a
runtime-protected protocol object (mt_core::layout::actor_reference): I cross every boundary and
the boundary engine never looks behind me (ADR-011 C.5). Holding me grants no access to the
actor's state (§14.1): I reach the actor only through messages.

Once a terminated actor's record is reclaimed — when nothing in the runtime refers to it any more
(ADR-017, M4 slice 0) — I stay what I was: the same object, with my name, answering #terminated,
and every message fails before acceptance with ActorUnavailable. The actor table reuses the
record's slot for a later actor under a new generation, and the id I carry names the slot and its
old generation, so I never reach that later actor.

An idle actor that nothing can reach is collected (§4.12.4, ""Collection of actors""; ADR-023 D.4): once
its init turn has ended, no turn runs, nothing waits in its mailbox, and nothing but its own state, or
that of other such actors, reaches me — no other object, process, message or root, and so no
ActorControl of it either, which holds me —, a collection takes the actor with what it holds. That is
no termination: no code runs, nothing is drained, reported or cancelled, and no message could ever
have arrived. Nothing observes it but RuntimeDiagnostics actors, actorCounts and
weakReferences: a weak structure that held me was cleared in the same collection. An actor that
something still reaches lives on, however long it stays idle: to keep one, keep me, in a global binding
or in the state of a process or of an actor that is itself kept. A busy actor stays, and so do the
actors of a request cycle, which are busy (RuntimeDiagnostics waitChains names them); a spawn that
finds the actor table full collects once before it signals ResourceExhausted, when idle actors
could go. An actor that holds an external resource still closes it through its own protocol:
reclamation sends it no message (Companion §1.4). Closing an actor that is no longer needed is
still the way to end it at a moment of the program's choosing.

Messages. send: aSymbol (and send:with:, send:with:with:, send:withArguments:) is a one-way send
and answers me; request: aSymbol (and its with: forms and request:withArguments:) answers a Task
whose observation is the reply future (§15.5; ADR-017 D.1): value, awaitOutcome, cancel. A
message names a selector and carries arguments, never a block (F-34.3-143): each argument must be
admissible for the actor (deeply shareable values, actor references, protocol objects such as a
Future or a SharedReference; §15.1, §34.1), otherwise the send signals BoundaryViolation before
anything is accepted. A send is accepted at one indivisible point (§15.2); a send that fails
before it — the actor is not #accepting (ActorUnavailable), its mailbox is full (MailboxFull, or
the sender waits when the mailbox admits by waiting, Companion §3), the ledger has no record
left (ResourceExhausted), the arguments are inadmissible — has no effect at all. The with: forms
allocate the Array of the arguments in the sender's allocation domain; where that is a sealed region
or one no longer the sender's, send:withArguments: and request:withArguments: take an Array made
before (AllocationDomain). Accepted messages start in acceptance order, so the sends of one process
to one actor keep its program order (§15.3). Sending is an effect: inside a transaction it signals
TransactionEffectError.
The runtime-internal checkpoint #actorAccepted follows every acceptance (ADR-017 G).

A request a turn makes to its own actor, or a cycle of requests between actors, cannot complete:
the actor's next turn starts only after the waiting turn ended (§13.1, §15.9.1). The runtime does
not resolve such a cycle; RuntimeDiagnostics waitChains names it. Two safe compositions avoid it:

1. Correlation identifier (§15.9.2). A turn records an identifier and the state it needs, sends
   the work to another actor with its own reference and the identifier, and returns. The other
   actor replies with a one-way completion message carrying the identifier; the completion turn
   revalidates the identifier and the actor's current state, which intervening turns may have
   changed, before applying the result.
2. Independent coordinator (§15.9.3). A turn hands shareable inputs and actor references to an
   independent Task, which makes the requests, observes their outcomes as data (awaitOutcome)
   and sends the result or the failure description back to the actor as a later message. The
   coordinator receives no actor-exclusive authority: it cannot capture the turn's state.

Request completion stays explicit (§15.9.5): a request's reply is the result of the turn that
ran it; work started by that turn and finished later is announced by a later message, never by
deferring the reply. Three things are distinct: the acknowledgment that work was started (the
reply of the initiating request), the initiating turn's result, and a later completion
notification."
Class {
	#name : #ActorReference,
	#superclass : #IdentityObject,
	#category : 'Kernel-Actors'
}

{ #category : #'instance creation' }
ActorReference class >> new [
	"References are created by Actor class >> spawn: (the actorSpawn primitive), never directly."
	^ self shouldNotImplement
]

{ #category : #sending }
ActorReference >> send: aSymbol [
	"One-way send of the unary aSymbol; answers the receiver once the message is accepted."
	^ self send: aSymbol withArguments: #()
]

{ #category : #sending }
ActorReference >> send: aSymbol with: anObject [
	"One-way send of the keyword aSymbol with one argument."
	^ self send: aSymbol withArguments: (Array with: anObject)
]

{ #category : #sending }
ActorReference >> send: aSymbol with: firstObject with: secondObject [
	"One-way send of the keyword aSymbol with two arguments."
	^ self send: aSymbol withArguments: (Array with: firstObject with: secondObject)
]

{ #category : #sending }
ActorReference >> send: aSymbol withArguments: anArray [
	"One-way send (§15.1–15.3): the arguments are validated for the actor and copied into the
	accepted message, which the sender can no longer read or change; answers the receiver after
	acceptance. A failure before acceptance accepts nothing (§15.2)."
	self privateSend: aSymbol arguments: anArray kind: #send.
	Checkpoint reach: #actorAccepted.
	^ self
]

{ #category : #requesting }
ActorReference >> request: aSymbol [
	"A request of the unary aSymbol: answers a Task whose observation is the reply future."
	^ self request: aSymbol withArguments: #()
]

{ #category : #requesting }
ActorReference >> request: aSymbol with: anObject [
	"A request of the keyword aSymbol with one argument; answers the Task."
	^ self request: aSymbol withArguments: (Array with: anObject)
]

{ #category : #requesting }
ActorReference >> request: aSymbol with: firstObject with: secondObject [
	"A request of the keyword aSymbol with two arguments; answers the Task."
	^ self request: aSymbol withArguments: (Array with: firstObject with: secondObject)
]

{ #category : #requesting }
ActorReference >> request: aSymbol withArguments: anArray [
	"A request (§15.5; ADR-017 D.1): answers a Task owned by the current process whose
	observation settles after the turn — a boundary-valid reply, a safe failure, a cancellation,
	or ActorTerminated when termination prevented the turn. cancel withdraws a message whose turn
	has not started and requests cooperative cancellation of a running one (§15.6); the actor
	selects pool and priority, so priority: is refused (§13.3)."
	| task |
	task := self privateSend: aSymbol arguments: anArray kind: #request.
	Checkpoint reach: #actorAccepted.
	^ task
]

{ #category : #requesting }
ActorReference >> request: aSymbol withArguments: anArray transferTo: aTransferReceiver [
	"A request whose reply moves by ownership transfer (§15.5): the turn answers a
	TransferResult, published into escrow for aTransferReceiver, which the current process
	created and which is bound to no other producer; answers the Task, whose observation
	completes with nil."
	| task |
	task := self privateRequest: aSymbol arguments: anArray transferTo: aTransferReceiver.
	Checkpoint reach: #actorAccepted.
	^ task
]

{ #category : #accessing }
ActorReference >> name [
	"The name the actor was spawned with, or nil."
	<primitive: #actorName>
	self primitiveFailed
]

{ #category : #accessing }
ActorReference >> state [
	"#accepting, #closing or #terminated (§15.7): an observation of the lifecycle, open to any
	holder."
	<primitive: #actorState>
	self primitiveFailed
]

{ #category : #testing }
ActorReference >> isAccepting [
	^ self state == #accepting
]

{ #category : #testing }
ActorReference >> isTerminated [
	^ self state == #terminated
]

{ #category : #printing }
ActorReference >> printOn: aStream [
	aStream nextPutAll: 'an ActorReference'.
	self name ifNotNil: [ :n | aStream nextPut: $(; nextPutAll: n; nextPut: $) ]
]

{ #category : #private }
ActorReference >> privateSend: aSymbol arguments: anArray kind: aKind [
	"The actorSend primitive (ADR-017 B.2): eligibility, argument validation, capacity, the
	fault hook and the ledger reservation, the message objects, the runtime-internal checkpoint
	#actorSendBeforeAcceptance, acceptance; aKind #send answers the receiver, #request the Task.
	The primitive signals TransactionEffectError, ActorUnavailable, MailboxFull,
	BoundaryViolation and ResourceExhausted itself, before any effect; it parks the sender when
	a waiting mailbox is full."
	<primitive: #actorSend>
	^ InvalidArgument signal: 'a message names a Symbol selector and an Array of arguments of its arity'
]

{ #category : #private }
ActorReference >> privateRequest: aSymbol arguments: anArray transferTo: aTransferReceiver [
	"The actorSend primitive for a request in transfer-result mode (ADR-017 D.1)."
	<primitive: #actorSend>
	^ InvalidArgument signal: 'a request names a Symbol selector, an Array of arguments of its arity and a TransferReceiver'
]

{ #category : #copying }
ActorReference >> deepCopyInto: copies [
	"An actor reference is a protocol object: its own deep copy (D174 (3))."
	^ self
]

{ #category : #copying }
ActorReference >> deepCopiesBySnapshot [
	"I am my own deep copy (deepCopyInto:), whoever may write me: deepCopy answers me as myself and
	never reads me (IdentityObject >> deepCopiesBySnapshot; D174 (3), D180)."
	^ false
]
