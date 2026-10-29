"The behaviour of a durable tool session's evaluator actor (the owner's decision D42, slice WS-E9.0; ADR-008 as amended): the second of the session's two processes, which runs its evaluations and holds what they answered — the inspector's handles and objects and the kept regions —, while the session's front process (a ToolSession, which spawns me as 'session <number> evaluations', ToolSession class >> evaluatorNameFor:) serves the socket and every other tool. I am a ToolSession without a connection: I inherit its operations and answer exactly those of ToolSession class >> evaluatorOperations — eval.evaluate, inspect.object, inspect.fields, inspect.id, inspect.release, inspect.elements, diag.owner and lifecycle.regions.

Each request is one actor request #answer: with the request's JSON text as it arrived from the page, and one turn of mine (ADR-017 C): I handle it as a session handles a message and answer the reply's JSON text — a String, a value, which crosses back to the front process; nothing of my objects does. My turns are serialised by my mailbox, so a request that reads my objects waits for the evaluation before it, while the front process keeps answering everything else. A turn's allocations, the regions it creates and the shared regions it manages are my actor's (ADR-017 A.3), so what an evaluation answered stays inspectable after its turn, and a cancel of an evaluation — the front process cancels its own request, the turn unwinds at its next send, backward jump or park (ADR-017 D.2) — ends that turn only: my state, the inspector's other objects and the regions go on. While an evaluation runs, its turn records its pid in the third cell of the session's control cell (the spawn's argument, a SharedReference; nil in the tests that need none), by which the listener finds the evaluation another tab's Processes view cancels (HttpServer >> cancelEvaluation:), and clears it as the evaluation ends, cancelled or not."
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
	"One forwarded request, handled in this turn: the reply as JSON text, exactly one per request."
	replies := OrderedCollection new.
	self handleText: aRequestText.
	^ replies isEmpty
		ifTrue: [ self errorText: nil tag: 'unavailable' text: 'the evaluator answered nothing' ]
		ifFalse: [ replies first ]
]

{ #category : #replying }
ToolEvaluator >> sendText: aString [
	"A reply of this turn: kept for answer:, which hands it back to the front process."
	replies add: aString
]

{ #category : #operations }
ToolEvaluator >> evaluate: args id: id [
	"eval.evaluate as a session evaluates (ToolSession >> evaluate:id:), its turn's pid recorded in the control cell's third cell for the evaluation's extent — whatever ends it, the cell is cleared."
	(control notNil and: [ control size >= 3 ]) ifFalse: [ ^ super evaluate: args id: id ].
	control at: 3 put: ConnectionTask activeProcessPid.
	^ [ super evaluate: args id: id ] ensure: [ control at: 3 put: nil ]
]
