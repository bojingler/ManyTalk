"One connection in the HttpServer's table (ADR-011 H.5, ADR-017 J): the socket handle, what the server keeps of the Task serving the connection, and the control cell the task writes and the server reads — cell 1 the connection's state, #request while the HTTP request is being served, #session once a WebSocket session runs; cell 2 the pid of the task's process (the one RuntimeDiagnostics processes and the page show), which the task records when it starts its session, so that the listener can find the connection server.cancelConnection names (ADR-021 D.5; slice WS-E8.4). The listener actor runs every slice in a fresh process (§13.2), and a Task is owner-bound to the process that created it (ADR-011 C.5), so task: keeps the two handles any later turn may use: the observation (a Future: isFinished reads isPending, outcome its Outcome through awaitOutcome — Level 0 observations) and the CancellationCapability (cancel, a bearer capability, §8.11.4); the Task itself is dropped with the turn that spawned it."
Class {
	#name : #ServerConnection,
	#superclass : #IdentityObject,
	#instVars : [ 'handle', 'observation', 'cancellation', 'control' ],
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
