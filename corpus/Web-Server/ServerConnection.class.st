"One connection in the HttpServer's table (ADR-011 H.5): the socket handle, the Task serving the connection (owner-bound to the server process, which is why the table is process-owned), the producer side of the transcript SharedQueue the server feeds and the connection task drains, and the control cells the task writes and the server reads — cell 1 the connection's state (#request while the HTTP request is being served, #session once a WebSocket session runs), cell 2 whether the session is subscribed to the transcript. offerTranscript: puts a piece of transcript text on the queue of a subscribed session unless the queue is full, so a session that does not drain — an evaluation in progress — loses what arrives meanwhile instead of blocking the server; isFinished reads the task's observation state (the server is its principal), outcome its Outcome once finished, cancel requests its cancellation."
Class {
	#name : #ServerConnection,
	#superclass : #Object,
	#instVars : [ 'handle', 'task', 'queue', 'control' ],
	#category : 'Web-Server'
}

{ #category : #'instance creation' }
ServerConnection class >> onHandle: aHandle queue: aSharedQueue control: aSharedReference [
	"The record of the connection aHandle, feeding aSharedQueue (the producer facade) and reading the two control cells of aSharedReference; the task is set once spawned."
	^ self basicNew setHandle: aHandle queue: aSharedQueue control: aSharedReference
]

{ #category : #initialization }
ServerConnection >> setHandle: aHandle queue: aSharedQueue control: aSharedReference [
	handle := aHandle.
	queue := aSharedQueue.
	control := aSharedReference
]

{ #category : #accessing }
ServerConnection >> handle [
	"The SmallInteger socket handle the task serves."
	^ handle
]

{ #category : #accessing }
ServerConnection >> task [
	"The Task serving the connection, or nil before it is spawned."
	^ task
]

{ #category : #accessing }
ServerConnection >> task: aTask [
	task := aTask
]

{ #category : #accessing }
ServerConnection >> queue [
	"The producer side of the transcript queue."
	^ queue
]

{ #category : #accessing }
ServerConnection >> control [
	"The SharedReference of the two control cells: state and subscription."
	^ control
]

{ #category : #testing }
ServerConnection >> hasSession [
	"Whether the task has upgraded the connection and runs a session (control cell 1)."
	^ (control at: 1) == #session
]

{ #category : #testing }
ServerConnection >> isSubscribed [
	"Whether the session asked for transcript output (control cell 2, written by the task)."
	^ (control at: 2) == true
]

{ #category : #testing }
ServerConnection >> isFinished [
	"Whether the task has ended, whatever its outcome; a Level 0 observation of its Future."
	^ task notNil and: [ task observation isPending not ]
]

{ #category : #accessing }
ServerConnection >> outcome [
	"The task's terminal outcome as data (spec section 9.8); parks until the task ends."
	^ task awaitOutcome
]

{ #category : #transcript }
ServerConnection >> offerTranscript: aString [
	"Put aString on the queue when the session is subscribed and the queue has room; answers whether it was taken. Never waits: a full queue drops the piece for this session."
	self isSubscribed ifFalse: [ ^ false ].
	queue isFull ifTrue: [ ^ false ].
	queue nextPut: aString.
	^ true
]

{ #category : #lifecycle }
ServerConnection >> cancel [
	"Request the task's cancellation (ADR-011 B.4); a task that has ended is left alone."
	task isNil ifFalse: [ task cancel ]
]
