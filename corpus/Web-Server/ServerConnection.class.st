"One connection in the HttpServer's table (ADR-011 H.5, ADR-017 J): the socket handle, what the server keeps of the Task serving the connection, and the control cell the task writes and the server reads — cell 1 the connection's state, #request while the HTTP request is being served, #session once a WebSocket session runs; cell 2 the pid of the task's process (the one RuntimeDiagnostics processes and the page show), which the task records when it starts its session, so that the listener can find the connection server.cancelConnection names (ADR-021 D.5; slice WS-E8.4); cell 3, since slice WS-E9.0, the pid of the process that runs the session's evaluation while one runs (the turn of its evaluator actor records it), by which the listener finds the session server.cancelEvaluation names. The listener actor runs every slice in a fresh process (§13.2), and a Task is owner-bound to the process that created it (ADR-011 C.5), so task: keeps the two handles any later turn may use: the observation (a Future: isFinished reads isPending, outcome its Outcome through awaitOutcome — Level 0 observations) and the CancellationCapability (cancel, a bearer capability, §8.11.4); the Task itself is dropped with the turn that spawned it.

A durable tool session (the owner's decision D42, slice WS-E9.0; ADR-008 as amended). When the connection's task upgrades to a WebSocket and asks the listener to attach it, a connection that presented no known session id becomes a session: beSession:number:queue: records its id (a SessionToken value: 16 bytes of operating-system entropy, compared in constant time and never printed), its number (counted by the listener from 1; the page and the processes view show it, never the id) and the reference of the session's request queue (a SharedQueue the session's front process consumes). presents: tells whether a presented id is this session's; hand: puts a SessionRequest on the queue — a newer connection's socket handle (#attach: a reload, or a second tab taking the session over) or a cancel of the session's evaluation — without ever waiting (false when the queue is full); retireSession forgets the id, so that it attaches nothing any more (the session's grace period ended, or its task is being cancelled), while the record stays until the task ends and pruneFinished forgets it."
Class {
	#name : #ServerConnection,
	#superclass : #IdentityObject,
	#instVars : [ 'handle', 'observation', 'cancellation', 'control', 'sessionToken', 'number', 'queue' ],
	#category : 'Web-Server'
}

{ #category : #'instance creation' }
ServerConnection class >> onHandle: aHandle control: aSharedReference [
	"The record of the connection aHandle, reading the control cell of aSharedReference; the task is set once spawned."
	^ self basicNew setHandle: aHandle control: aSharedReference
]

{ #category : #initialization }
ServerConnection >> setHandle: aHandle control: aSharedReference [
	handle := aHandle.
	control := aSharedReference
]

{ #category : #accessing }
ServerConnection >> handle [
	"The SmallInteger socket handle the task serves."
	^ handle
]

{ #category : #accessing }
ServerConnection >> task: aTask [
	"Keep the observation and a cancellation capability of aTask, which the calling process (its principal) spawned."
	observation := aTask observation.
	cancellation := aTask cancellation
]

{ #category : #accessing }
ServerConnection >> observation [
	"The Future of the task serving the connection, or nil before it is spawned."
	^ observation
]

{ #category : #accessing }
ServerConnection >> cancellation [
	"The CancellationCapability of the task, or nil before it is spawned."
	^ cancellation
]

{ #category : #accessing }
ServerConnection >> control [
	"The SharedReference of the control cell: the connection's state."
	^ control
]

{ #category : #accessing }
ServerConnection >> pid [
	"The pid of the task's process, as the task recorded it in cell 2 of the control cell when it started its session (ConnectionTask >> serve), or nil before that — and for a control cell of one cell."
	^ control size >= 2 ifTrue: [ control at: 2 ] ifFalse: [ nil ]
]

{ #category : #accessing }
ServerConnection >> evaluationPid [
	"The pid of the process running the session's evaluation, as its evaluator recorded it in cell 3 of the control cell (ToolEvaluator), or nil when none runs — and for a control cell of fewer cells."
	^ control size >= 3 ifTrue: [ control at: 3 ] ifFalse: [ nil ]
]

{ #category : #testing }
ServerConnection >> hasSession [
	"Whether the task has upgraded the connection and runs a session (the control cell)."
	^ (control at: 1) == #session
]

{ #category : #testing }
ServerConnection >> isFinished [
	"Whether the task has ended, whatever its outcome; a Level 0 observation of its Future."
	^ observation notNil and: [ observation isPending not ]
]

{ #category : #accessing }
ServerConnection >> outcome [
	"The task's terminal outcome as data (spec section 9.8); parks until the task ends."
	^ observation awaitOutcome
]

{ #category : #lifecycle }
ServerConnection >> cancel [
	"Request the task's cancellation (ADR-011 B.4); a task that has ended is left alone."
	cancellation isNil ifFalse: [ cancellation cancel ]
]

{ #category : #sessions }
ServerConnection >> beSession: aSessionToken number: anInteger queue: aSharedReference [
	"The connection's task runs a durable session from now on (slice WS-E9.0): its id, its number and the reference of the queue its front process consumes."
	sessionToken := aSessionToken.
	number := anInteger.
	queue := aSharedReference
]

{ #category : #sessions }
ServerConnection >> isSession [
	"Whether a live session id belongs to the connection: a durable session that may still be attached to."
	^ sessionToken notNil
]

{ #category : #sessions }
ServerConnection >> number [
	"The session's number, counted by the listener from 1, or nil."
	^ number
]

{ #category : #sessions }
ServerConnection >> queue [
	"The SharedReference of the session's request queue, or nil."
	^ queue
]

{ #category : #sessions }
ServerConnection >> presents: aStringOrNil [
	"Whether aStringOrNil is this session's id, compared in constant time (SessionToken >> matches:); false for a retired session and for a connection that is no session."
	^ sessionToken notNil and: [ sessionToken matches: aStringOrNil ]
]

{ #category : #sessions }
ServerConnection >> retireSession [
	"Forget the session's id: it attaches nothing any more. The record stays until its task ends."
	sessionToken := nil
]

{ #category : #sessions }
ServerConnection >> hand: aSessionRequest [
	"Put aSessionRequest on the session's queue, as its one producer, without waiting: false when the queue is full (the session takes its requests within a poll slice, so only a session that no longer serves lets it fill) or there is none."
	| facade |
	queue isNil ifTrue: [ ^ false ].
	facade := SharedQueue on: queue.
	facade isFull ifTrue: [ ^ false ].
	facade nextPut: aSessionRequest.
	^ true
]
