"The body of the Task an HttpServer spawns per accepted connection (ADR-008, ADR-011 H.5, ADR-017 J). I am built inside the task from the values that crossed its boundary — the socket handle (a SmallInteger), the token text, the assets directory or nil, the SharedReference of the control cell, the session class, the listener actor's reference and the sources writer's reference (or nil each) — and I serve the connection to completion: I wait for the request head by polling the socket with short reads (each a park of this task, ADR-011 B.3) until input arrives or HttpRequestHandler headTimeoutMillis pass, let an HttpRequestHandler read and answer the request or upgrade it, and, for an upgraded connection, record the state #session and my process's pid in the control cell (activeProcessPid; the listener finds the connection server.cancelConnection names by it, ADR-021 D.5), hand the session the listener's reference (listener:, what server.stop sends #stop to and server.cancelConnection asks) and the sources writer's (sourcesWriter:, what rewrites the Tonel files under manytalk serve --sources-dir, ADR-021 D.6) and run it until the connection ends. My process is named 'connection <handle>', so the processes tool (diag.processes) shows one row per connection. Whatever ends the run, the socket is closed, and run answers nil: a task's result crosses back to the server as a value, and I am process-owned.

Nothing of the server reaches me: the handler is mine, built from the token text; the socket is mine, built from the handle; the listener is reached only through its reference, by messages. For the tests I am also built over a MemorySocket and a ready handler (onSocket:handler:controlReference:), which exercises everything but the spawn; headTimeoutMillis: shortens the head wait there.

Durable tool sessions (the administrator's decision D42, slice WS-E9.0; ADR-008 as amended). With a listener, an upgraded connection whose session can be durable (a ToolSession: it answers serveAs:token:queue:control:) is not simply run: I ask the listener to attach it (HttpServer >> attach:handle:queue:token:, a request), presenting the session id the page sent (HttpRequestHandler >> presentedSession), my handle, the reference of a fresh request queue (sessionQueueCapacity requests) and a fresh SessionToken. When a live session presents that id, the listener hands it my socket and answers #attached: I leave the socket open — the session's front process serves it now — and end. Otherwise the answer is the number of the new session my record became: I name my process 'session <number>', record #session and my pid, and run the session as its front process (ToolSession >> serveAs:token:queue:control:, then run), handing it the queue and the control cell. A refusal (#busy, #unknown, no listener answering) closes the socket; the page then reconnects.

Since slice WS-MC3 (ADR-035 C.5, D.3) my handler knows the bound port (port:), which its Host and Origin rules name, and under manytalk serve --mcp the route of /mcp (mcpRoute:): an exchange of /mcp runs in my process, its message handed to the endpoint's inbox and its reply awaited while I poll the socket, so an MCP request, like every request, is one connection task.

The socket's holder (slice WS-MV3b, its review's M1): the host refuses every net primitive on a handle to any process but its holder, so the listener hands each accepted socket over with a key (key:, NetSocket class >> handOver:), which I claim first (run); to attach my socket to a live session I hand it over again and the session claims it, and when no session takes it I claim it back.

The queue of a new session is a quick one, for one producer and one consumer: the listener alone has its reference and puts a SessionRequest in one of its turns (ServerConnection >> hand:), and this task becomes the session's front process, which reads it."
Class {
	#name : #ConnectionTask,
	#superclass : #IdentityObject,
	#instVars : [ 'handle', 'socket', 'handler', 'controlReference', 'listener', 'sourcesWriter', 'headTimeoutMillis', 'handedOver', 'key' ],
	#category : 'Web-Server'
}

{ #category : #'instance creation' }
ConnectionTask class >> onHandle: aHandle token: aTokenText assetsDir: aPathStringOrNil controlReference: aControlReference sessionClass: aClassOrNil listener: aListenerOrNil [
	"As onHandle:token:assetsDir:controlReference:sessionClass:listener:sourcesWriter: without a sources writer."
	^ self onHandle: aHandle token: aTokenText assetsDir: aPathStringOrNil controlReference: aControlReference sessionClass: aClassOrNil listener: aListenerOrNil sourcesWriter: nil
]

{ #category : #'instance creation' }
ConnectionTask class >> onHandle: aHandle token: aTokenText assetsDir: aPathStringOrNil controlReference: aControlReference sessionClass: aClassOrNil listener: aListenerOrNil sourcesWriter: aWriterOrNil [
	"The task body for the connection aHandle (a SmallInteger mt-net handed out), checking the token spelled aTokenText, serving assets from aPathStringOrNil (nil: the embedded ones), writing the control cell over aControlReference, building sessions with aClassOrNil (nil declines upgrades) and handing them the listener actor's reference aListenerOrNil and the sources writer's reference aWriterOrNil."
	| handler |
	handler := HttpRequestHandler token: (SessionToken withText: aTokenText).
	handler assetsDir: aPathStringOrNil.
	handler sessionClass: aClassOrNil.
	^ (self basicNew setHandle: aHandle socket: (NetSocket onHandle: aHandle) handler: handler controlReference: aControlReference)
		listener: aListenerOrNil;
		sourcesWriter: aWriterOrNil;
		yourself
]

{ #category : #constants }
ConnectionTask class >> sessionQueueCapacity [
	"How many requests of the listener a durable session's queue holds: newer connections presenting its id and cancels of its evaluation, which its front process takes within a poll slice."
	^ 16
]

{ #category : #diagnostics }
ConnectionTask class >> activeProcessPid [
	"The pid of the active process as the diagnostics name it (RuntimeDiagnostics processes, section 31), or nil: its own row — the snapshot answers the calling process's row from the process itself, running, under its name, and first: since slice WS-E9.2 a process another worker runs is listed with its name too —, the first running row whose name is the active process's name. A diagnostic identity: server.cancelConnection names a connection by it, as the processes tool shows it (ADR-021 D.5)."
	| name row |
	name := Processor activeProcess name.
	name isNil ifTrue: [ ^ nil ].
	row := RuntimeDiagnostics processes
		detect: [ :each | (each at: 4) == #running and: [ (each at: 2) = name ] ]
		ifNone: [ nil ].
	^ row isNil ifTrue: [ nil ] ifFalse: [ row at: 1 ]
]

{ #category : #'instance creation' }
ConnectionTask class >> onSocket: aSocket handler: aHandler controlReference: aControlReferenceOrNil [
	"A task body over an existing socket (a MemorySocket in tests) and a configured handler; the process keeps its name."
	^ self basicNew setHandle: nil socket: aSocket handler: aHandler controlReference: aControlReferenceOrNil
]

{ #category : #initialization }
ConnectionTask >> setHandle: aHandleOrNil socket: aSocket handler: aHandler controlReference: aControlReferenceOrNil [
	handle := aHandleOrNil.
	socket := aSocket.
	handler := aHandler.
	controlReference := aControlReferenceOrNil.
	headTimeoutMillis := HttpRequestHandler headTimeoutMillis
]

{ #category : #accessing }
ConnectionTask >> listener [
	"The listener actor's reference handed to the session, or nil."
	^ listener
]

{ #category : #accessing }
ConnectionTask >> listener: anActorReferenceOrNil [
	listener := anActorReferenceOrNil
]

{ #category : #accessing }
ConnectionTask >> sourcesWriter [
	"The sources writer's reference handed to the session, or nil."
	^ sourcesWriter
]

{ #category : #accessing }
ConnectionTask >> sourcesWriter: aWriterReferenceOrNil [
	sourcesWriter := aWriterReferenceOrNil
]

{ #category : #accessing }
ConnectionTask >> port: anIntegerOrNil [
	"The bound port, for my handler's Host and Origin rules (ADR-035 D.3)."
	handler port: anIntegerOrNil
]

{ #category : #accessing }
ConnectionTask >> mcpRoute: anHttpMcpRouteOrNil [
	"The route of /mcp under manytalk serve --mcp (ADR-035 C.5), or nil."
	handler mcpRoute: anHttpMcpRouteOrNil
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

{ #category : #accessing }
ConnectionTask >> key: aKeyOrNil [
	"The key that hands my socket over to my process (slice WS-MV3b), which run claims first; nil claims nothing (a test's socket)."
	key := aKeyOrNil
]

{ #category : #running }
ConnectionTask >> run [
	"Serve the connection to completion and answer nil; whatever ends the serving — the end of the connection, a failure, a cancellation requested by the server (ADR-011 B.4) —, the socket is closed. The process is named first, so that every connection shows up in the processes tool under its handle."
	handle isNil ifFalse: [ Processor activeProcess name: 'connection ', handle printString ].
	key isNil ifFalse: [ NetSocket claim: handle key: key ].
	[ self serve ] ensure: [ handedOver == true ifFalse: [ socket close ] ].
	^ nil
]

{ #category : #running }
ConnectionTask >> serve [
	"Wait for the request, let the handler answer or upgrade it, and run the session of an upgraded connection until it ends (the session subscribes to the Transcript service itself, ToolSession). The control cell gets the state #session and, in its second cell when it has one, this task's pid, before any evaluation can rename the process."
	| session |
	self awaitRequestHead ifFalse: [ ^ self ].
	session := handler handleConnection: socket.
	session isNil ifTrue: [ ^ self ].
	session listener: listener.
	session sourcesWriter: sourcesWriter.
	(listener notNil and: [ handle notNil and: [ session respondsTo: #serveAs:token:queue:control: ] ])
		ifTrue: [ ^ self serveDurable: session ].
	self recordSession.
	session run
]

{ #category : #running }
ConnectionTask >> recordSession [
	"Write #session into the control cell and, into its second cell when it has one, this task's pid as the diagnostics name it — before any evaluation can rename the process."
	controlReference isNil ifTrue: [ ^ self ].
	controlReference at: 1 put: #session.
	controlReference size >= 2 ifTrue: [ controlReference at: 2 put: self class activeProcessPid ]
]

{ #category : #running }
ConnectionTask >> serveDurable: aSession [
	"An upgraded connection of a durable tool session (slice WS-E9.0): ask the listener to attach it to the live session whose id the page presented, or else to make this connection a new session. #attached: the session's front process serves the socket from now on, which this task leaves open as it ends. A number: this task runs the new session under it. Anything else closes the socket, and the page reconnects."
	| queue token passed answer |
	queue := SharedQueue new: self class sessionQueueCapacity producers: #one consumers: #one.
	token := SessionToken generate.
	"Slice WS-MV3b: the socket handed over, so that a live session that takes it can claim it."
	passed := NetSocket handOver: handle.
	answer := [ (listener
			request: #attach:handle:key:queue:token:
			withArguments: { handler presentedSession. handle. passed. queue reference. token }) value ]
		on: Error
		do: [ :error | error return: #unavailable ].
	answer == #attached ifTrue: [
		handedOver := true.
		^ self ].
	NetSocket claim: handle key: passed.
	answer isInteger ifFalse: [ ^ self ].
	Processor activeProcess name: 'session ', answer printString.
	self recordSession.
	aSession serveAs: answer token: token queue: queue control: controlReference.
	aSession run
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
