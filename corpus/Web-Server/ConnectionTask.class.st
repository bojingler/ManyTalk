"The body of the Task an HttpServer spawns per accepted connection (ADR-008, ADR-011 H.5). I am built inside the task from the values that crossed its boundary — the socket handle (a SmallInteger), the token text, the assets directory or nil, the SharedReferences of the transcript queue and of the control cells, and the session class — and I serve the connection to completion: I wait for the request head by polling the socket with short reads (each a park of this task, ADR-011 B.3) until input arrives or HttpRequestHandler headTimeoutMillis pass, let an HttpRequestHandler read and answer the request or upgrade it, and, for an upgraded connection, record the state #session in the first control cell, hand the session the consumer side of the transcript queue and the control cells (transcriptQueue:control:) and run it until the connection ends. My process is named 'connection <handle>', so the processes tool (diag.processes) shows one row per connection. Whatever ends the run, the socket is closed, and run answers nil: a task's result crosses back to the server as a value, and I am process-owned.

Nothing of the server reaches me: the handler is mine, built from the token text; the socket is mine, built from the handle; the queue facade is mine, built from the reference (SharedQueue class comment). For the tests I am also built over a MemorySocket and a ready handler (onSocket:handler:queueReference:controlReference:), which exercises everything but the spawn; headTimeoutMillis: shortens the head wait there."
Class {
	#name : #ConnectionTask,
	#superclass : #Object,
	#instVars : [ 'handle', 'socket', 'handler', 'queueReference', 'controlReference', 'headTimeoutMillis' ],
	#category : 'Web-Server'
}

{ #category : #'instance creation' }
ConnectionTask class >> onHandle: aHandle token: aTokenText assetsDir: aPathStringOrNil queueReference: aQueueReference controlReference: aControlReference sessionClass: aClassOrNil [
	"The task body for the connection aHandle (a SmallInteger mt-net handed out), checking the token spelled aTokenText, serving assets from aPathStringOrNil (nil: the embedded ones), consuming the transcript queue over aQueueReference, writing the control cells over aControlReference and building sessions with aClassOrNil (nil declines upgrades)."
	| handler |
	handler := HttpRequestHandler token: (SessionToken withText: aTokenText).
	handler assetsDir: aPathStringOrNil.
	handler sessionClass: aClassOrNil.
	^ self basicNew setHandle: aHandle socket: (NetSocket onHandle: aHandle) handler: handler queueReference: aQueueReference controlReference: aControlReference
]

{ #category : #'instance creation' }
ConnectionTask class >> onSocket: aSocket handler: aHandler queueReference: aQueueReferenceOrNil controlReference: aControlReferenceOrNil [
	"A task body over an existing socket (a MemorySocket in tests) and a configured handler; the process keeps its name."
	^ self basicNew setHandle: nil socket: aSocket handler: aHandler queueReference: aQueueReferenceOrNil controlReference: aControlReferenceOrNil
]

{ #category : #initialization }
ConnectionTask >> setHandle: aHandleOrNil socket: aSocket handler: aHandler queueReference: aQueueReferenceOrNil controlReference: aControlReferenceOrNil [
	handle := aHandleOrNil.
	socket := aSocket.
	handler := aHandler.
	queueReference := aQueueReferenceOrNil.
	controlReference := aControlReferenceOrNil.
	headTimeoutMillis := HttpRequestHandler headTimeoutMillis
]

{ #category : #accessing }
ConnectionTask >> handle [
	"The socket handle, or nil for a task built over a socket object."
	^ handle
]

{ #category : #accessing }
ConnectionTask >> handler [
	^ handler
]

{ #category : #accessing }
ConnectionTask >> headTimeoutMillis [
	"How long I wait for the first bytes of the request before giving the connection up."
	^ headTimeoutMillis
]

{ #category : #accessing }
ConnectionTask >> headTimeoutMillis: milliseconds [
	headTimeoutMillis := milliseconds
]

{ #category : #running }
ConnectionTask >> run [
	"Serve the connection to completion and answer nil; whatever ends the serving — the end of the connection, a failure, a cancellation requested by the server (ADR-011 B.4) —, the socket is closed. The process is named first, so that every connection shows up in the processes tool under its handle."
	handle isNil ifFalse: [ Processor activeProcess name: 'connection ', handle printString ].
	[ self serve ] ensure: [ socket close ].
	^ nil
]

{ #category : #running }
ConnectionTask >> serve [
	"Wait for the request, let the handler answer or upgrade it, and run the session of an upgraded connection until it ends."
	| session |
	self awaitRequestHead ifFalse: [ ^ self ].
	session := handler handleConnection: socket.
	session isNil ifTrue: [ ^ self ].
	controlReference isNil ifFalse: [ controlReference at: 1 put: #session ].
	session
		transcriptQueue: (queueReference isNil ifTrue: [ nil ] ifFalse: [ SharedQueue on: queueReference ])
		control: controlReference.
	session run
]

{ #category : #running }
ConnectionTask >> awaitRequestHead [
	"Whether input is waiting on the socket: poll it with short reads (each a park of this task, ADR-011 B.3) until bytes arrive, the peer closes or headTimeoutMillis pass since the wait began. A socket whose poll fails counts as having input, so that serving it discovers the failure and closes it."
	| deadline |
	deadline := SystemClock monotonicMillis + headTimeoutMillis.
	[ [ socket poll: HttpServer pollTimeoutMillis ] on: NetError do: [:ex | true ] ] whileFalse: [
		SystemClock monotonicMillis > deadline ifTrue: [ ^ false ] ].
	^ true
]
