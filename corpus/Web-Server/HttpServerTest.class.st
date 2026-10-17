"The server of ADR-008 in the M2 process model (ADR-011 H.5), without a network: the routing of HttpRequestHandler through HttpServer (the token-gated page, public assets, errors, the token check on /ws), whole connections over MemorySockets (a request answered and closed, bad requests, a complete upgrade whose EchoSession runs to the close frame, a declined upgrade), the ConnectionTask over a MemorySocket (a request served, a session run with the control cells written, a silent peer dropped after the head wait), the acceptor's table over a real Task spawned for a handle no socket answers to (the task ends on the network failure, is forgotten by pruneFinished, is cancelled by shutDown), the transcript take protocol of the host device, and the fan-out records (offerTranscript: feeds subscribed sessions with room on their queue)."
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
	self assert: WebAssets paths size equals: 8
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
	control := SharedStorage size: 2 initial: nil.
	control at: 1 put: #request.
	socket := MemorySocket on: ('GET /web/style.css HTTP/1.1', self crlf, 'Host: 127.0.0.1', self crlf, self crlf) utf8Encoded.
	task := ConnectionTask onSocket: socket handler: self handler queueReference: nil controlReference: control.
	self assert: task run isNil.
	self assert: (WebText does: socket written utf8Decoded startWith: 'HTTP/1.1 200 OK').
	self deny: socket isOpen.
	self assert: (control at: 1) == #request.
	self assert: (control at: 2) isNil
]

{ #category : #tests }
HttpServerTest >> testConnectionTaskRunsAnUpgradedSession [
	| handler control queue socket task |
	handler := self handler.
	handler sessionClass: EchoSession.
	control := SharedStorage size: 2 initial: nil.
	control at: 1 put: #request.
	queue := SharedQueue new: 4.
	socket := MemorySocket on: self upgradeBytes.
	task := ConnectionTask onSocket: socket handler: handler queueReference: queue reference controlReference: control.
	task run.
	self assert: (control at: 1) == #session.
	self assert: (control at: 2) isNil.
	self deny: socket isOpen.
	self assertEchoedOn: socket
]

{ #category : #tests }
HttpServerTest >> testConnectionTaskDropsASilentPeer [
	| socket task |
	socket := MemorySocket on: #[].
	socket beSilent.
	task := ConnectionTask onSocket: socket handler: self handler queueReference: nil controlReference: nil.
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
	self assert: (record task isKindOf: Task).
	self assert: record handle equals: self bogusHandle.
	self deny: record hasSession.
	self deny: record isSubscribed.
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
HttpServerTest >> testOffersTranscriptToSubscribedSessionsWithRoom [
	| subscribedQueue subscribed otherQueue other |
	subscribedQueue := SharedQueue new: 2.
	subscribed := ServerConnection onHandle: 1 queue: subscribedQueue control: (SharedStorage size: 2 initial: nil).
	subscribed control at: 1 put: #session; at: 2 put: true.
	otherQueue := SharedQueue new: 2.
	other := ServerConnection onHandle: 2 queue: otherQueue control: (SharedStorage size: 2 initial: nil).
	other control at: 1 put: #session.
	self assert: subscribed hasSession.
	self assert: subscribed isSubscribed.
	self deny: other isSubscribed.
	self assert: (subscribed offerTranscript: 'one').
	self deny: (other offerTranscript: 'one').
	self assert: (subscribed offerTranscript: 'two').
	self deny: (subscribed offerTranscript: 'dropped').
	self assert: subscribedQueue size equals: 2.
	self assert: (SharedQueue on: subscribedQueue reference) next equals: 'one'.
	self assert: otherQueue isEmpty.
	self deny: subscribed isFinished
]

{ #category : #tests }
HttpServerTest >> testTakesTranscriptOutputFromTheDevice [
	"The take protocol of ADR-011 C.4: privateTake answers everything written since the last take, once, and nil when nothing was written."
	| taken |
	Transcript privateTake.
	self assert: Transcript privateTake isNil.
	Transcript show: 'take '; show: 'me'.
	taken := Transcript privateTake.
	self assert: (taken isKindOf: String).
	self assert: (taken includesSubstring: 'take me').
	self assert: Transcript privateTake isNil
]
