"The behaviour of a durable tool session's evaluator actor (the administrator's decision D42, slice WS-E9.0; ADR-008 as amended): the second of the session's two processes, which runs its evaluations and holds what they answered — the inspector's handles and objects and the kept regions —, while the session's front process (a ToolSession, which spawns me as 'session <number> evaluations', ToolSession class >> evaluatorNameFor:) serves the socket and every other tool. I am a ToolSession without a connection: I inherit its operations and answer exactly those of ToolSession class >> evaluatorOperations — eval.evaluate, test.run, inspect.object, inspect.fields, inspect.id, inspect.release, inspect.elements, diag.owner and lifecycle.regions.

Each request is one actor request #answer: with the request's JSON text as it arrived from the page, and one turn of mine (ADR-017 C): I handle it as a session handles a message and answer the reply's JSON text — a String, a value, which crosses back to the front process; nothing of my objects does. My turns are serialised by my mailbox, so a request that reads my objects waits for the evaluation before it, while the front process keeps answering everything else. A turn's allocations, the regions it creates and the shared regions it manages are my actor's (ADR-017 A.3), so what an evaluation answered stays inspectable after its turn, and a cancel of an evaluation — the front process cancels its own request, the turn unwinds at its next send, backward jump or park (ADR-017 D.2) — ends that turn only: my state, the inspector's other objects and the regions go on. While an evaluation runs, its turn records its pid in the third cell of the session's control cell (the spawn's argument, a SharedReference; nil in the tests that need none), by which the listener finds the evaluation another tab's Processes view cancels (HttpServer >> cancelEvaluation:), and clears it as the evaluation ends, cancelled or not.

The actors an evaluation answers (slice WS-E9.2; ADR-021 D.7 as ADR-022 J row 9 ships it): I keep every ActorControl or ActorReference an evaluation answers, as I keep its regions, taking a control's reference in that evaluation's turn — its principal, the one process that may (ActorControl >> reference) —, and I put the reference on the front process's actor queue (shareActorsThrough:, my first message after the init turn), so that the front process answers lifecycle.actors, an evaluation running or not. Each of my turns is a fresh process, so a control an earlier evaluation's turn spawned speaks for that turn alone (section 15.7; ADR-017 E.2): the front process lists such an actor without offering to close it.

Test runs (test.run; ADR-035 E.3, slice WS-MC2) run in my turns too, their pid recorded as an evaluation's, with the application's package names the front process forwarded with the request (applicationPackagesFor:), since I hold no sources writer; a workspace's run writes its progress and its counts so far into the control cell's fifth to eleventh cells.

An evaluation with waitAtError (D243) waits at its error in its turn, asking through the EvaluationWait that the front process sent me before the first one (waitThrough:); my mailbox waits with it.

An MCP workspace's evaluator (ADR-035 C.4, J.3; slice WS-MC1a) reads its origin, the workspace handle, from the control cell's fourth cell, which the MCP endpoint writes (ToolSession >> origin): its evaluations run with ChangeJournal origin bound to it and their journal entries carry it."
Class {
	#name : #ToolEvaluator,
	#superclass : #ToolSession,
	#instVars : [ 'replies' ],
	#category : 'Web-Tools'
}

{ #category : #'instance creation' }
ToolEvaluator class >> newActorBehaviour: aControlReferenceOrNil [
	"The init turn of the evaluator actor (ADR-017 E.1): an evaluator recording its evaluations' pids in the control cell aControlReferenceOrNil."
	^ (self on: nil) evaluationCell: aControlReferenceOrNil; yourself
]

{ #category : #initialization }
ToolEvaluator >> evaluationCell: aControlReferenceOrNil [
	"The session's control cell, whose third cell holds the pid of the running evaluation, or nil."
	control := aControlReferenceOrNil
]

{ #category : #answering }
ToolEvaluator >> answer: aRequestText [
	"One forwarded request, handled in this turn: the reply as JSON text, exactly one per request. Since slice WS-MC1a an MCP workspace's evaluator records its turn's pid in the control cell's third cell for every request, an inspection's too (recordingTurn:), so that a request that does not answer — a printOn: that never returns — is cancelled as an evaluation is (ADR-035 E.4)."
	replies := OrderedCollection new.
	"Since slice WS-MV6 every request runs as my session's evaluation (asEvaluationDo:): an
	inspection prints and reads the objects evaluations left, whose methods then change code as
	the evaluation's — a workspace's checked at the install point (D143) — rather than as nobody's."
	self asEvaluationDo: [
		(control notNil and: [ control size >= 4 ])
			ifTrue: [ self recordingTurn: [ self handleText: aRequestText ] ]
			ifFalse: [ self handleText: aRequestText ] ].
	replies isEmpty ifTrue: [ ^ self errorText: nil tag: 'unavailable' text: 'the evaluator answered nothing' ].
	"Only a String crosses back, told by its class (slice WS-MV6)."
	^ (SystemChange isPlainText: replies first)
		ifTrue: [ SystemChange freshText: replies first ]
		ifFalse: [ self errorText: nil tag: 'unavailable' text: (SystemChange plainText: replies first what: 'the evaluator''s reply') ]
]

{ #category : #replying }
ToolEvaluator >> sendText: aString [
	"A reply of this turn: kept for answer:, which hands it back to the front process."
	replies add: aString
]

{ #category : #'operations - actors' }
ToolEvaluator >> shareActorsThrough: aSharedReference [
	"The front process's actor queue (slice WS-E9.2), its first message after my init turn: I put on it the reference of every actor an evaluation of mine answers and I keep, so that lifecycle.actors — answered by the front process, an evaluation running or not — lists it."
	actorQueue := SharedQueue on: aSharedReference
]

{ #category : #'operations - actors' }
ToolEvaluator >> shareActor: anActorReference [
	"Hand the front process the reference of an actor I keep (keepActor:control:), unless its queue is full — it takes them within a poll slice —: a reference crosses every boundary, the control does not (owner-bound, and mine)."
	(actorQueue isNil or: [ actorQueue isFull ]) ifTrue: [ ^ self ].
	(Behavior classOf: anActorReference) == ActorReference ifFalse: [ ^ self ].
	actorQueue nextPut: anActorReference
]

{ #category : #operations }
ToolEvaluator >> waitThrough: aSharedReference [
	"The front process's EvaluationWait (D243), its message before the first evaluation with waitAtError."
	wait := EvaluationWait on: aSharedReference
]

{ #category : #operations }
ToolEvaluator >> evaluate: args id: id [
	"eval.evaluate as a session evaluates (ToolSession >> evaluate:id:), its turn's pid recorded in the control cell's third cell for the evaluation's extent — whatever ends it, the cell is cleared (recordingTurn:)."
	^ self recordingTurn: [ super evaluate: args id: id ]
]

{ #category : #operations }
ToolEvaluator >> runTests: args id: id [
	"test.run as a session runs it (ToolSession >> runTests:id:; slice WS-MC2, ADR-035 E.3), its turn's pid recorded in the control cell's third cell for the run's extent, so that the run is cancelled as an evaluation is."
	^ self recordingTurn: [ super runTests: args id: id ]
]

{ #category : #'operations - tests' }
ToolEvaluator >> testGraceMillisFor: args [
	"How long a cancelled test of a run has to end: as my front process forwarded it (ToolSession >> forwardedTestRun:id:; slice WS-LIM)."
	^ args at: 'graceMillis' ifAbsent: [ nil ]
]

{ #category : #operations }
ToolEvaluator >> applicationPackagesFor: args [
	"The application's package names as the front process forwarded them with a test run (ToolSession >> forwardedTestRun:id:): I hold no sources writer to ask."
	| names |
	names := args at: 'application' ifAbsent: [ nil ].
	^ names isArray ifTrue: [ (names select: [ :each | each isKindOf: String ]) asArray ] ifFalse: [ nil ]
]

{ #category : #operations }
ToolEvaluator >> recordingTurn: aBlock [
	"aBlock's value, this turn's pid recorded in the control cell's third cell meanwhile — for an evaluation always, for any other request of an MCP workspace's evaluator (answer:; its cell has a fourth, the handle; slice WS-MC1a) —, the cell cleared whatever ends it: the pid is written inside the block whose cleanup clears it, since a cancel may come at any moment, before the write or just after it (slice WS-LIM; a pid left there would keep the workspace busy for good). A cell already holding a pid (the request's turn recording it, around this one) is left to its holder; no other turn writes between my look and my write, an actor running one turn at a time, so that what I clear is mine."
	(control notNil and: [ control size >= 3 and: [ (control at: 3) isNil ] ]) ifFalse: [ ^ aBlock value ].
	^ [ control at: 3 put: ConnectionTask activeProcessPid.
	  aBlock value ] ensure: [ control at: 3 put: nil ]
]
