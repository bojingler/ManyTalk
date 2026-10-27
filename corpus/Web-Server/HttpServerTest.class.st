"The server of ADR-008: the routing of HttpRequestHandler through HttpServer (the token-gated page, public assets, errors, the token check on /ws), whole connections over MemorySockets (a request answered and closed, bad requests, a complete upgrade whose EchoSession runs to the close frame, a declined upgrade), the ConnectionTask over a MemorySocket (a request served, a session run with the control cell written, a silent peer dropped after the head wait), the connection table over a real Task spawned for a handle no socket answers to (the task ends on the network failure, is forgotten by pruneFinished, is cancelled by shutDown — through the observation and the cancellation capability the table keeps, ADR-017 J), and the listener actor of M3 (ADR-017 J), bound to a free loopback port: it serves in turns under its name and terminates after #stop, its last slice closing it. Everything but the listener actor runs without a network."
Class {
	#name : #HttpServerTest,
	#superclass : #TestCase,
	#category : 'Web-Server'
}

{ #category : #support }
HttpServerTest >> crlf [
	^ #[13 10] utf8Decoded
]

{ #category : #support }
HttpServerTest >> server [
	^ HttpServer on: 0 token: (SessionToken withText: 'secret')
]

{ #category : #support }
HttpServerTest >> handler [
	"A request handler with the test token, declining upgrades until a session class is set."
	^ HttpRequestHandler token: (SessionToken withText: 'secret')
]

{ #category : #support }
HttpServerTest >> request: aString [
	^ HttpRequest parseHead: aString utf8Encoded
]

{ #category : #support }
HttpServerTest >> upgradeHead [
	^ 'GET /ws?token=secret HTTP/1.1', self crlf, 'Host: 127.0.0.1', self crlf, 'Upgrade: websocket', self crlf, 'Connection: Upgrade', self crlf, 'Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==', self crlf, 'Sec-WebSocket-Version: 13'
]

{ #category : #support }
HttpServerTest >> upgradeBytes [
	"An upgrade request followed by a masked text frame and a masked close frame: one whole echo session."
	| writer |
	writer := ByteWriter new.
	writer nextPutUtf8: self upgradeHead; nextPutUtf8: self crlf; nextPutUtf8: self crlf.
	writer nextPutAll: ((WebSocketFrame text: 'ping me') maskedWith: #[1 2 3 4]) encode.
	writer nextPutAll: ((WebSocketFrame close: 1000 reason: '') maskedWith: #[1 2 3 4]) encode.
	^ writer contents
]

{ #category : #support }
HttpServerTest >> assertEchoedOn: aSocket [
	"The bytes aSocket received are the handshake, the echo of 'ping me' and the close frame."
	| reply |
	reply := MemorySocket on: aSocket written.
	self assert: (WebText does: (reply readUntilDoubleCrlf: 100000 timeout: nil) utf8Decoded startWith: 'HTTP/1.1 101 Switching Protocols').
	self assert: (reply next: 15 timeout: nil) equals: #[129 13], 'echo: ping me' utf8Encoded.
	self assert: (reply next: 4 timeout: nil) equals: #[136 2 3 232].
	self assert: reply atEnd
]

{ #category : #support }
HttpServerTest >> bogusHandle [
	"A connection handle mt-net never handed out: every operation on it fails with NetError inside the task, which therefore ends on its own."
	^ 123456789
]

{ #category : #tests }
HttpServerTest >> testServesThePageOnlyWithTheToken [
	| response |
	response := self server routeRequest: (self request: 'GET /?token=secret HTTP/1.1').
	self assert: response status equals: 200.
	self assert: (response headerAt: 'Content-Type') equals: 'text/html; charset=utf-8'.
	self assert: response body equals: WebAssets indexHtml.
	self assert: (WebText does: response body utf8Decoded startWith: '<!doctype html>').
	self assert: (response headerAt: 'Content-Security-Policy') equals: HttpResponse contentSecurityPolicy.
	self assert: (response headerAt: 'Cache-Control') equals: 'no-store'.
	self assert: (self server routeRequest: (self request: 'GET /index.html?token=secret HTTP/1.1')) body equals: WebAssets indexHtml.
	self assert: (self server routeRequest: (self request: 'GET /?x=1&token=secret HTTP/1.1')) status equals: 200.
	self assert: (self server routeRequest: (self request: 'GET / HTTP/1.1')) status equals: 403.
	self assert: (self server routeRequest: (self request: 'GET /index.html HTTP/1.1')) status equals: 403.
	self assert: (self server routeRequest: (self request: 'GET /?token=wrong HTTP/1.1')) status equals: 403.
	self assert: (self server routeRequest: (self request: 'GET /?x=1 HTTP/1.1')) status equals: 403
]

{ #category : #tests }
HttpServerTest >> testServesScriptsAndStylesWithoutAToken [
	| var response |
	response := self server routeRequest: (self request: 'GET /web/app.js HTTP/1.1').
	self assert: response status equals: 200.
	self assert: (response headerAt: 'Content-Type') equals: 'text/javascript; charset=utf-8'.
	self assert: response body equals: WebAssets appJs.
	response := self server routeRequest: (self request: 'GET /web/style.css HTTP/1.1').
	self assert: (response headerAt: 'Content-Type') equals: 'text/css; charset=utf-8'.
	self assert: response body equals: WebAssets styleCss.
	self assert: (self server routeRequest: (self request: 'GET /web/mt-transcript.js HTTP/1.1')) body equals: WebAssets mtTranscriptJs.
	self assert: (self server routeRequest: (self request: 'GET /web/mt-workspace.js HTTP/1.1')) body equals: WebAssets mtWorkspaceJs.
	self assert: (self server routeRequest: (self request: 'GET /web/mt-browser.js HTTP/1.1')) body equals: WebAssets mtBrowserJs.
	self assert: (self server routeRequest: (self request: 'GET /web/mt-processes.js HTTP/1.1')) body equals: WebAssets mtProcessesJs.
	self assert: (self server routeRequest: (self request: 'GET /web/mt-regions.js HTTP/1.1')) body equals: WebAssets mtRegionsJs.
	self assert: (self server routeRequest: (self request: 'GET /web/mt-inspector.js HTTP/1.1')) body equals: WebAssets mtInspectorJs.
	self assert: WebAssets paths size equals: 10
]

{ #category : #tests }
HttpServerTest >> testUnknownPathsAndMethods [
	self assert: (self server routeRequest: (self request: 'GET /nope HTTP/1.1')) status equals: 404.
	self assert: (self server routeRequest: (self request: 'GET /favicon.ico HTTP/1.1')) status equals: 204.
	self assert: (self server routeRequest: (self request: 'GET /web/ HTTP/1.1')) status equals: 404.
	self assert: (self server routeRequest: (self request: 'GET /web/../index.html HTTP/1.1')) status equals: 404.
	self assert: (self server routeRequest: (self request: 'POST / HTTP/1.1')) status equals: 405.
	self assert: (self server routeRequest: (self request: 'PUT /web/app.js HTTP/1.1')) status equals: 405
]

{ #category : #tests }
HttpServerTest >> testWebSocketUpgradeNeedsTheToken [
	| server |
	server := self server.
	self assert: (server routeRequest: (self request: 'GET /ws HTTP/1.1')) status equals: 403.
	self assert: (server routeRequest: (self request: 'GET /ws?token=wrong HTTP/1.1')) status equals: 403.
	self assert: (server routeRequest: (self request: 'GET /ws?token=secret HTTP/1.1')) status equals: 400.
	self assert: (server routeRequest: (self request: self upgradeHead)) isNil.
	self assert: (server routeRequest: (self request: 'POST /ws?token=secret HTTP/1.1')) status equals: 405
]

{ #category : #tests }
HttpServerTest >> testUrlCarriesTheToken [
	self assert: self server url equals: 'http://127.0.0.1:0/?token=secret'
]

{ #category : #tests }
HttpServerTest >> testHandlesAWholeHttpConnection [
	| socket written |
	socket := MemorySocket on: ('GET /web/style.css HTTP/1.1', self crlf, 'Host: 127.0.0.1', self crlf, self crlf) utf8Encoded.
	self assert: (self server handleConnection: socket) isNil.
	written := socket written.
	self assert: (WebText does: written utf8Decoded startWith: 'HTTP/1.1 200 OK').
	self assert: (written copyFrom: written size - WebAssets styleCss size + 1 to: written size) equals: WebAssets styleCss.
	self deny: socket isOpen
]

{ #category : #tests }
HttpServerTest >> testAnswersBadRequestsAndSilentClients [
	| var socket |
	socket := MemorySocket on: ('NONSENSE', self crlf, self crlf) utf8Encoded.
	self server handleConnection: socket.
	self assert: (WebText does: socket written utf8Decoded startWith: 'HTTP/1.1 400 Bad Request').
	self deny: socket isOpen.
	socket := MemorySocket on: #[].
	self server handleConnection: socket.
	self assert: socket written equals: #[].
	self deny: socket isOpen.
	socket := MemorySocket on: ('GET / HTTP/1.1', self crlf, 'Content-Length: 99999999', self crlf, self crlf) utf8Encoded.
	self server handleConnection: socket.
	self assert: (WebText does: socket written utf8Decoded startWith: 'HTTP/1.1 400 Bad Request')
]

{ #category : #tests }
HttpServerTest >> testUpgradesAndRunsTheSession [
	| handler socket session |
	handler := self handler.
	handler sessionClass: EchoSession.
	socket := MemorySocket on: self upgradeBytes.
	session := handler handleConnection: socket.
	self assert: (session isKindOf: EchoSession).
	self assert: socket isOpen.
	self assert: session received isEmpty.
	session run.
	self assert: session received asArray equals: #('ping me').
	self deny: socket isOpen.
	self assertEchoedOn: socket
]

{ #category : #tests }
HttpServerTest >> testDeclinedUpgradesAreClosed [
	| writer socket |
	writer := ByteWriter new.
	writer nextPutUtf8: self upgradeHead; nextPutUtf8: self crlf; nextPutUtf8: self crlf.
	socket := MemorySocket on: writer contents.
	self assert: (self server handleConnection: socket) isNil.
	self deny: socket isOpen.
	self assert: (WebText does: socket written utf8Decoded startWith: 'HTTP/1.1 101 Switching Protocols')
]

{ #category : #tests }
HttpServerTest >> testConnectionTaskServesARequest [
	| control socket task |
	control := SharedStorage size: 1 initial: #request.
	socket := MemorySocket on: ('GET /web/style.css HTTP/1.1', self crlf, 'Host: 127.0.0.1', self crlf, self crlf) utf8Encoded.
	task := ConnectionTask onSocket: socket handler: self handler controlReference: control.
	self assert: task run isNil.
	self assert: (WebText does: socket written utf8Decoded startWith: 'HTTP/1.1 200 OK').
	self deny: socket isOpen.
	self assert: (control at: 1) == #request
]

{ #category : #tests }
HttpServerTest >> testConnectionTaskRunsAnUpgradedSession [
	"The upgraded connection's task writes #session into its control cell and, into the second cell the server's table reads, its own pid as the diagnostics name it (ADR-021 D.5: what server.cancelConnection finds the connection by); here the task body runs in this test's process."
	| handler control socket task |
	Processor activeProcess name: 'httpUpgradeProbe'.
	handler := self handler.
	handler sessionClass: EchoSession.
	control := SharedStorage size: 2 initial: nil.
	control at: 1 put: #request.
	socket := MemorySocket on: self upgradeBytes.
	task := ConnectionTask onSocket: socket handler: handler controlReference: control.
	task run.
	self assert: (control at: 1) == #session.
	self assert: (control at: 2) isInteger.
	self assert: (control at: 2) equals: ConnectionTask activeProcessPid.
	self deny: socket isOpen.
	self assertEchoedOn: socket
]

{ #category : #tests }
HttpServerTest >> testCancelsAConnectionThroughTheTable [
	"server.cancelConnection's listener side (ADR-021 D.5; slice WS-E8.4): cancelConnection: finds the connection whose task recorded the pid in its control cell's second cell and cancels the task through the CancellationCapability the table keeps — the task, parked in a long sleep, settles cancelled at its park (ADR-011 B.4) —, answering #cancelled; a pid no connection of the table has is #notFound and touches nothing. The record is built over a task of the test's own (addConnection:), whose pid the test records as a ConnectionTask records its own: from one snapshot in which the parked task's row names it."
	| server control task var record var pid var outcome |
	server := self server.
	control := SharedStorage size: 2 initial: nil.
	control at: 1 put: #session.
	task := Task execute: [
		Processor activeProcess name: 'httpCancelTarget'.
		SystemClock sleepMillis: 60000.
		#notCancelled ].
	[ record := ServerConnection onHandle: self bogusHandle control: control.
	record task: task.
	server addConnection: record.
	pid := nil.
	[ pid isNil ] whileTrue: [
		pid := (RuntimeDiagnostics processes
			detect: [ :row | (row at: 2) = 'httpCancelTarget' and: [ (row at: 4) == #waiting ] ]
			ifNone: [ nil ]) ifNotNil: [ :row | row at: 1 ].
		pid isNil ifTrue: [ Processor yield ] ].
	control at: 2 put: pid.
	self assert: pid equals: record pid.
	self assert: #notFound equals: (server cancelConnection: pid + 1000000).
	self deny: record isFinished.
	self assert: #cancelled equals: (server cancelConnection: pid).
	outcome := record outcome.
	self assert: outcome isCancelled.
	server pruneFinished.
	self assert: 0 equals: server connectionCount ]
		ensure: [ task cancel ]
]

{ #category : #tests }
HttpServerTest >> testConnectionTaskDropsASilentPeer [
	| socket task |
	socket := MemorySocket on: #[].
	socket beSilent.
	task := ConnectionTask onSocket: socket handler: self handler controlReference: nil.
	task headTimeoutMillis: 0.
	task run.
	self assert: socket written equals: #[].
	self deny: socket isOpen
]

{ #category : #tests }
HttpServerTest >> testSpawnsATaskPerAcceptedConnection [
	"accepted: spawns the connection's Task and records it; a handle no socket answers to makes the task end on its network failure, after which pruneFinished forgets it. The outcome is observed as data (awaitOutcome), the one wait that parks this test until the task has ended."
	| server record outcome |
	server := self server.
	record := server accepted: self bogusHandle.
	self assert: server connectionCount equals: 1.
	self assert: server sessionCount equals: 0.
	self assert: (record observation isKindOf: Future).
	self assert: (record cancellation isKindOf: CancellationCapability).
	self assert: record handle equals: self bogusHandle.
	self deny: record hasSession.
	outcome := record outcome.
	self assert: outcome isSucceeded.
	self assert: outcome result isNil.
	self assert: record isFinished.
	server pruneFinished.
	self assert: server connectionCount equals: 0
]

{ #category : #tests }
HttpServerTest >> testShutDownCancelsTheConnectionTasks [
	| server record outcome |
	server := self server.
	record := server accepted: self bogusHandle.
	server shutDown.
	self assert: server connectionCount equals: 0.
	self deny: server isStarted.
	outcome := record outcome.
	self assert: (outcome isSucceeded or: [ outcome isCancelled ]).
	self assert: record isFinished
]

{ #category : #tests }
HttpServerTest >> testRecordsTheConnectionStateFromItsControlCell [
	| record |
	record := ServerConnection onHandle: 1 control: (SharedStorage size: 1 initial: #request).
	self deny: record hasSession.
	self deny: record isFinished.
	record control at: 1 put: #session.
	self assert: record hasSession.
	record cancel
]

{ #category : #tests }
HttpServerTest >> testListenerActorServesUntilStopped [
	"ADR-017 J: spawnListener binds a free loopback port and hands it to a listener actor whose turns are serving slices, under the name the processes tool shows; #stop is served between two slices, shuts the server down, and the slice queued behind it closes the actor. Nothing queued is discarded, so the actor reports nothing to its reporter, the Transcript service; afterwards every message is refused before acceptance. Once nothing refers to the terminated actor its record is reclaimed (ADR-017, M4 slice 0): the snapshot then no longer lists it, and while it does, it counts no failure."
	| server reference var row queue deadline pieces |
	server := self server.
	server sessionClass: EchoSession.
	reference := server spawnListener.
	self deny: server isStarted.
	self assert: reference name equals: HttpServer listenerName.
	self assert: reference isAccepting.
	self assert: (reference request: #isRunning) value.
	row := RuntimeDiagnostics actors detect: [ :each | (each at: 9) = reference identityHash ] ifNone: [ nil ].
	self assert: row notNil.
	"Its mailbox has the published default capacity (Foundation §15.10; slice A14)."
	self assert: (row at: 5) equals: Actor defaultMailboxCapacity.
	queue := SharedQueue new: 16.
	Transcript subscribe: queue reference.
	reference send: #stop.
	deadline := SystemClock monotonicMillis + 10000.
	[ reference isTerminated or: [ SystemClock monotonicMillis > deadline ] ] whileFalse: [ Processor yield ].
	Transcript flush.
	Transcript unsubscribe: queue reference.
	self assert: reference isTerminated.
	self should: [ reference request: #isRunning ] raise: ActorUnavailable.
	row := RuntimeDiagnostics actors detect: [ :each | (each at: 9) = reference identityHash ] ifNone: [ nil ].
	self assert: (row isNil or: [ (row at: 8) = 0 ]).
	pieces := OrderedCollection new.
	[ queue isEmpty ] whileFalse: [ pieces add: queue next ].
	self deny: (pieces anySatisfy: [ :each | each includesSubstring: HttpServer listenerName ])
]
