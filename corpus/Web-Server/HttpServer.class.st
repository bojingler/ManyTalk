"The HTTP/1.1 and WebSocket server of ADR-008, bound to 127.0.0.1: the acceptor of the M2 process model (ADR-011 H.5). run binds the listener and repeats one turn: accept the next connection (netAccept parks the server process, ADR-011 B.3, for acceptWaitMillis), spawn one Task per accepted connection — a ConnectionTask that reads the request, checks the session token, serves the asset or upgrades to a WebSocket and runs the session (ToolSession for the tools) —, record it in the connection table, take the transcript text the host device accumulated since the last turn (Transcript privateTake, the transcriptTake primitive) and put it on the SharedQueue of every subscribed session, and forget the connections whose task has ended. Only values, shared references and a class cross into a connection task: the socket handle (a SmallInteger), the token text, the assets directory, the SharedReferences of the queue and of the control cells, and the session class — never the server, a block or a socket object. Request routing (the token-gated page, the public assets, the upgrade) is HttpRequestHandler's, which the tasks and the tests share; routeRequest: and handleConnection: forward to mine.

What follows: several tabs are served concurrently, and an evaluation that does not return blocks its own connection only; transcript output written by any process reaches every subscribed browser session after at most two short waits (the acceptor's accept wait and the session's read poll, pollTimeoutMillis each); a session that does not drain its queue — an evaluation in progress — loses the transcript text beyond the queue's capacity (transcriptQueueCapacity pieces, one piece per server turn). The connection table is process-owned by the acceptor, which alone reads and writes it (a Task is owner-bound and cannot live in shared storage, ADR-011 C.5); the per-connection shared state is the queue and the two control cells the task writes and the server reads (ServerConnection). stop makes run return after its turn; shutDown cancels every connection task (ADR-011 B.4: the request is delivered at the task's park, and its ensure: block closes the socket) and closes the listener. Milestone M3 makes the listener and the sessions actors and replaces the transcript device round trip with the Transcript actor."
Class {
	#name : #HttpServer,
	#superclass : #Object,
	#instVars : [ 'port', 'listener', 'handler', 'running', 'connections' ],
	#category : 'Web-Server'
}

{ #category : #'instance creation' }
HttpServer class >> on: aPort [
	"A server for aPort (0 picks a free port) with a fresh session token."
	^ self on: aPort token: SessionToken generate
]

{ #category : #'instance creation' }
HttpServer class >> on: aPort token: aSessionToken [
	^ self basicNew setPort: aPort token: aSessionToken
]

{ #category : #constants }
HttpServer class >> acceptTimeoutMillis [
	"How long run waits for a connection while no connection is open, before checking whether it was stopped."
	^ 1000
]

{ #category : #constants }
HttpServer class >> pollTimeoutMillis [
	"How long one wait of the server's turn and of a session's poll lasts while connections are open: the accept wait of the acceptor and the read poll of every connection task, which bound the latency of the transcript fan-out and of a session noticing its queue."
	^ 20
]

{ #category : #constants }
HttpServer class >> transcriptQueueCapacity [
	"How many pieces of transcript text (one per server turn) a session's queue holds before the server drops further pieces for that session; a session drains its queue at every poll, so only an evaluation in progress lets it fill."
	^ 256
]

{ #category : #initialization }
HttpServer >> setPort: aPort token: aSessionToken [
	port := aPort.
	handler := HttpRequestHandler token: aSessionToken.
	running := false.
	connections := OrderedCollection new
]

{ #category : #accessing }
HttpServer >> port [
	"The configured port, or the bound one once started."
	^ port
]

{ #category : #accessing }
HttpServer >> token [
	^ handler token
]

{ #category : #accessing }
HttpServer >> url [
	"The URL that opens the tool page: 127.0.0.1, the port, and the session token as the query parameter. The one place the token appears in clear; manytalk serve prints it once."
	^ handler token urlForPort: port
]

{ #category : #accessing }
HttpServer >> handler [
	"The request handler the connection tasks are configured like: token, assets directory, session class."
	^ handler
]

{ #category : #accessing }
HttpServer >> assetsDir [
	"The directory the assets are served from instead of the embedded WebAssets, or nil."
	^ handler assetsDir
]

{ #category : #accessing }
HttpServer >> assetsDir: aPathStringOrNil [
	"Serve the files of the directory named by aPathStringOrNil (absolute, as the host resolved it) instead of the embedded assets; nil restores the embedded ones. The host grants the image read access to that directory only (SystemFile)."
	handler assetsDir: aPathStringOrNil
]

{ #category : #accessing }
HttpServer >> sessionClass [
	^ handler sessionClass
]

{ #category : #accessing }
HttpServer >> sessionClass: aClassOrNil [
	"The class whose on: builds the session of each authenticated WebSocketConnection inside its connection task (HttpRequestHandler >> sessionClass:); nil declines every upgrade."
	handler sessionClass: aClassOrNil
]

{ #category : #accessing }
HttpServer >> connectionCount [
	"How many connections the table holds: tasks spawned and not yet forgotten."
	^ connections size
]

{ #category : #accessing }
HttpServer >> sessionCount [
	"How many of the connections have been upgraded and run a session, as their control cells report."
	^ connections count: [:each | each hasSession]
]

{ #category : #testing }
HttpServer >> isRunning [
	^ running
]

{ #category : #testing }
HttpServer >> isStarted [
	"Whether the listener is bound."
	^ listener notNil
]

{ #category : #lifecycle }
HttpServer >> start [
	"Bind the listener on 127.0.0.1 (port 0 picks a free one, which port then answers); nothing happens when it is bound already. Answers the receiver."
	listener isNil ifTrue: [
		listener := NetListener on: port.
		port := listener port ]
]

{ #category : #lifecycle }
HttpServer >> run [
	"Serve until stop is called, or until the process is ended from outside (manytalk serve ends on Ctrl-C): bind if not yet started, name the process for the processes tool, then repeat serveOnce. The listener and every connection are closed on the way out, whatever ends the loop."
	self start.
	running := true.
	Processor activeProcess name: 'web server'.
	[ [ running ] whileTrue: [ self serveOnce ] ] ensure: [ self shutDown ]
]

{ #category : #lifecycle }
HttpServer >> serveOnce [
	"One turn of the server: accept a connection if one arrives within the wait and spawn its task, fan the transcript out, forget the finished tasks."
	self acceptOne.
	self distributeTranscript.
	self pruneFinished
]

{ #category : #lifecycle }
HttpServer >> stop [
	"Make run return after its current turn."
	running := false
]

{ #category : #lifecycle }
HttpServer >> shutDown [
	"Cancel every connection task (ADR-011 B.4: the request is delivered at the task's park and its ensure: block closes the socket), forget them and close the listener."
	connections do: [:each | each cancel].
	connections := OrderedCollection new.
	listener isNil ifFalse: [
		listener close.
		listener := nil ]
]

{ #category : #announcing }
HttpServer >> announceOn: aTranscript [
	"Print the URL with the session token once, for a server started from Smalltalk (WebTools serve); manytalk serve prints url itself."
	handler token announceOn: aTranscript port: port
]

{ #category : #accepting }
HttpServer >> acceptWaitMillis [
	"How long acceptOne waits: the full accept timeout while nothing is open, one poll slice otherwise, so that the transcript is fanned out and finished tasks are forgotten promptly."
	^ connections isEmpty
		ifTrue: [ self class acceptTimeoutMillis ]
		ifFalse: [ self class pollTimeoutMillis ]
]

{ #category : #accepting }
HttpServer >> acceptOne [
	"Accept the next connection if one arrives in time, and spawn its task."
	| socket |
	socket := listener acceptTimeout: self acceptWaitMillis.
	socket isNil ifFalse: [ self accepted: socket handle ]
]

{ #category : #accepting }
HttpServer >> accepted: aHandle [
	"Register a freshly accepted connection, aHandle being the SmallInteger mt-net answered: create its transcript queue and its control cells (1: the state, #request until the task upgrades it to #session; 2: whether the session is subscribed to the transcript), spawn the task, and answer the table record. Public for the tests, which pass a handle no socket answers to."
	| queue control record |
	queue := SharedQueue new: self class transcriptQueueCapacity.
	control := SharedStorage size: 2 initial: nil.
	control at: 1 put: #request.
	record := ServerConnection onHandle: aHandle queue: queue control: control.
	record task: (self
		spawnTaskOn: aHandle
		token: handler token text
		assetsDir: handler assetsDir
		queue: queue reference
		control: control
		sessionClass: handler sessionClass).
	connections add: record.
	^ record
]

{ #category : #accepting }
HttpServer >> spawnTaskOn: aHandle token: aTokenText assetsDir: aPathStringOrNil queue: aQueueReference control: aControlReference sessionClass: aClassOrNil [
	"The connection's Task (ADR-011 H.5). The spawned block imports my arguments only — immutable bindings holding a SmallInteger, a String, a String or nil, two SharedReferences and a class or nil, all admissible at the boundary (ADR-011 C.5) — and never self; the task builds its own ConnectionTask over them."
	^ Task execute: [ (ConnectionTask onHandle: aHandle token: aTokenText assetsDir: aPathStringOrNil queueReference: aQueueReference controlReference: aControlReference sessionClass: aClassOrNil) run ]
]

{ #category : #serving }
HttpServer >> distributeTranscript [
	"Take the transcript text the host device accumulated since the last turn and offer it to every subscribed session (ADR-011 H.5); nothing happens when nothing was written."
	| text |
	text := Transcript privateTake.
	text isNil ifTrue: [ ^ self ].
	self distribute: text
]

{ #category : #serving }
HttpServer >> distribute: aString [
	"Offer one piece of transcript text to every connection: a subscribed session with room on its queue takes it."
	connections do: [:each | each offerTranscript: aString]
]

{ #category : #serving }
HttpServer >> pruneFinished [
	"Forget every connection whose task has ended (its ensure: block closed the socket). A task that failed is reported on the Transcript, which reaches the browser sessions and nothing else."
	connections copy do: [:each |
		each isFinished ifTrue: [
			self reportFailureOf: each.
			connections remove: each ifAbsent: [ nil ] ] ]
]

{ #category : #serving }
HttpServer >> reportFailureOf: aServerConnection [
	"Write one line about a connection task that ended in failure (a bug in the server code: network failures end a task normally) to the Transcript."
	| outcome description |
	outcome := aServerConnection outcome.
	outcome isFailed ifFalse: [ ^ self ].
	description := outcome failureDescription.
	Transcript
		show: 'connection ', aServerConnection handle printString, ' failed: ', description tag asString;
		show: (description messageText isNil ifTrue: [ '' ] ifFalse: [ ': ', description messageText ]);
		cr
]

{ #category : #routing }
HttpServer >> routeRequest: aRequest [
	"The response for aRequest, or nil for a valid, authenticated WebSocket upgrade of /ws (HttpRequestHandler)."
	^ handler routeRequest: aRequest
]

{ #category : #serving }
HttpServer >> handleConnection: aSocket [
	"Serve one request on aSocket to completion in the calling process, as a connection task would (HttpRequestHandler): nil, or the session of an upgraded connection."
	^ handler handleConnection: aSocket
]
