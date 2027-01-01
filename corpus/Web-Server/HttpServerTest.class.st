"The server of ADR-008: the routing of HttpRequestHandler through HttpServer (the token-gated page, public assets, errors, the token check on /ws), whole connections over MemorySockets (a request answered and closed, bad requests, a complete upgrade whose EchoSession runs to the close frame, a declined upgrade), the ConnectionTask over a MemorySocket (a request served, a session run with the control cell written, a silent peer dropped after the head wait), the connection table over a real Task spawned for a handle no socket answers to (the task ends on the network failure, is forgotten by pruneFinished, is cancelled by shutDown — through the observation and the cancellation capability the table keeps, ADR-017 J), and the listener actor of M3 (ADR-017 J), bound to a free loopback port — port 0, the system's choice, since slice WS-J5a: a fixed port met another run of the suite binding it at the same moment (the release gate's runs side by side) or a throw-away server of the same range —: it serves in turns under its name and terminates after #stop, its last slice closing it; and since slice WS-E9.0 (the administrator's decision D42) the table of durable sessions — a connection presenting no id or an unknown one made a new session under the next number, one presenting a live session's id handed to that session as a SessionRequest #attach on its queue and answered #attached, a full queue #busy, a retired or cancelled session's id attaching nothing —, the hand-over of a cancel of an evaluation to the session whose control cell names its pid, the session id presented as the upgrade's session parameter only after the token (a wrong token is 403 whatever id is presented), and SessionRequest a value; since slice WS-MC3b (the re-check of slice WS-MC3) a body refused before a byte of it is read on every route that takes none, and on /mcp a malformed Content-Length 400 and an oversize one 413, each message the error's own text. Since slice WS-L1a's review a failure's 500 carries the error's class name alone, never its text. Everything but the listener actor runs without a network."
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
HttpServerTest >> port [
	"The port the tests' servers and handlers are configured with — never bound: the listener actor's test binds port 0 instead (slice WS-J5a) — and their requests' Host names (ADR-035 D.3: every request names 127.0.0.1:<port> or localhost:<port>)."
	^ 8799
]

{ #category : #support }
HttpServerTest >> host [
	^ 'Host: 127.0.0.1:', self port printString
]

{ #category : #support }
HttpServerTest >> server [
	^ HttpServer on: self port token: (SessionToken withText: 'secret')
]

{ #category : #support }
HttpServerTest >> handler [
	"A request handler with the test token and port, declining upgrades until a session class is set."
	^ (HttpRequestHandler token: (SessionToken withText: 'secret')) port: self port; yourself
]

{ #category : #support }
HttpServerTest >> request: aString [
	"A request from its head; one without a Host header names the server's (ADR-035 D.3), as browsers and MCP clients do."
	| request |
	request := HttpRequest parseHead: aString utf8Encoded.
	(request headerAt: 'host') isNil ifTrue: [ request addHeaderLine: self host ].
	^ request
]

{ #category : #support }
HttpServerTest >> mcpServer [
	"A server with the route of /mcp (ADR-035 C.5; slice WS-MC3): the MCP token 'mcpsecret', a queue for the inbox, and an exchange class that is never reached by routeRequest:."
	^ self server mcpRoute: (HttpMcpRoute token: 'mcpsecret' inbox: (SharedQueue new: 4) reference exchangeClass: Object); yourself
]

{ #category : #support }
HttpServerTest >> upgradeHead [
	^ 'GET /ws?token=secret HTTP/1.1', self crlf, self host, self crlf, 'Upgrade: websocket', self crlf, 'Connection: Upgrade', self crlf, 'Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==', self crlf, 'Sec-WebSocket-Version: 13'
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
	self assert: (self server routeRequest: (self request: 'GET /web/mt-system.js HTTP/1.1')) body equals: WebAssets mtSystemJs.
	self assert: (self server routeRequest: (self request: 'GET /web/mt-changes.js HTTP/1.1')) body equals: WebAssets mtChangesJs.
	self assert: (self server routeRequest: (self request: 'GET /web/mt-approvals.js HTTP/1.1')) body equals: WebAssets mtApprovalsJs.
	self assert: WebAssets paths size equals: 13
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
HttpServerTest >> testEveryRouteNeedsTheServersHost [
	"ADR-035 D.3 (slice WS-MC3), the second line against DNS rebinding: the page, the assets, /ws and /mcp answer only a request whose Host names 127.0.0.1:<port> or localhost:<port> — the name in any case —, every other is 403 before its token is read."
	| server |
	server := self mcpServer.
	#('Host: 127.0.0.1:8799' 'Host: localhost:8799' 'Host: LocalHost:8799') do: [ :host |
		self assert: (server routeRequest: (self request: 'GET /web/app.js HTTP/1.1', self crlf, host)) status equals: 200 ].
	self assert: (server routeRequest: (self request: 'GET /?token=secret HTTP/1.1', self crlf, 'Host: 127.0.0.1:8799')) status equals: 200.
	#('Host: evil.example:8799' 'Host: 127.0.0.1' 'Host: 127.0.0.1:8798' 'Host: localhost' 'Host: 127.0.0.1:8799.evil.example') do: [ :host |
		#('GET /?token=secret HTTP/1.1' 'GET /web/app.js HTTP/1.1' 'GET /ws?token=secret HTTP/1.1' 'POST /mcp HTTP/1.1' 'GET /favicon.ico HTTP/1.1') do: [ :line |
			self assert: (server routeRequest: (self request: line, self crlf, host)) status equals: 403 ] ].
	self assert: ((HttpRequestHandler token: (SessionToken withText: 'secret')) routeRequest: (self request: 'GET /web/app.js HTTP/1.1')) status equals: 403
]

{ #category : #tests }
HttpServerTest >> testThePageOpenedAtLocalhostIsSentTo127001 [
	"With its token, and only with it: a wrong one is refused as ever, and the refusal leads nowhere. The body doesn't hold the token, and no browser keeps the answer."
	| server |
	server := self server.
	#('/' '/index.html') do: [ :path |
		#('localhost:8799' 'LocalHost:8799') do: [ :host | | response |
			response := server routeRequest: (self request: 'GET ', path, '?token=secret HTTP/1.1', self crlf, 'Host: ', host).
			self assert: 307 equals: response status.
			self assert: 'http://127.0.0.1:8799/?token=secret' equals: (response headerAt: 'Location').
			self assert: 'no-store' equals: (response headerAt: 'Cache-Control').
			self assert: 'no-referrer' equals: (response headerAt: 'Referrer-Policy').
			self deny: (response body utf8Decoded includesSubstring: 'secret') ].
		#('' '?token=wrong') do: [ :query | | response |
			response := server routeRequest: (self request: 'GET ', path, query, ' HTTP/1.1', self crlf, 'Host: localhost:8799').
			self assert: 403 equals: response status.
			self assert: (response headerAt: 'Location') isNil ] ]
]

{ #category : #tests }
HttpServerTest >> testAWebSocketUpgradeFromAnotherOriginIsRefused [
	"ADR-035 D.3: a /ws upgrade carrying an Origin other than the server's is refused 403 before its token; the server's own origin, under either name, and none at all go on."
	| server |
	server := self server.
	self assert: (server routeRequest: (self request: self upgradeHead, self crlf, 'Origin: http://127.0.0.1:8799')) isNil.
	self assert: (server routeRequest: (self request: self upgradeHead, self crlf, 'Origin: http://localhost:8799')) isNil.
	self assert: (server routeRequest: (self request: self upgradeHead)) isNil.
	#('Origin: http://evil.example' 'Origin: null' 'Origin: http://127.0.0.1:8798' 'Origin: https://127.0.0.1:8799') do: [ :origin |
		self assert: (server routeRequest: (self request: self upgradeHead, self crlf, origin)) status equals: 403 ]
]

{ #category : #tests }
HttpServerTest >> testEachTokenOpensItsOwnRoutesAlone [
	"ADR-035 D.3 (the administrator's decision D119, question 9): the MCP token, as Authorization: Bearer, opens /mcp alone — the page's token there is a wrong token, 401 with WWW-Authenticate: Bearer —, and the page and /ws compare the page's token alone, so the MCP token there is 403; an Origin other than the server's is 403 on /mcp; GET on /mcp is 405; without a route /mcp is no route (405 for a POST, as for every path)."
	| server |
	server := self mcpServer.
	self assert: (server routeRequest: (self request: 'POST /mcp HTTP/1.1', self crlf, 'Authorization: Bearer mcpsecret')) equals: #mcp.
	self assert: (server routeRequest: (self request: 'DELETE /mcp HTTP/1.1', self crlf, 'Authorization: bearer mcpsecret')) equals: #mcp.
	#('' 'Authorization: Bearer secret' 'Authorization: Bearer wrong' 'Authorization: Basic mcpsecret' 'Authorization: mcpsecret') do: [ :header | | response |
		response := server routeRequest: (self request: 'POST /mcp HTTP/1.1', (header isEmpty ifTrue: [ '' ] ifFalse: [ self crlf, header ])).
		self assert: response status equals: 401.
		self assert: (response headerAt: 'WWW-Authenticate') equals: 'Bearer' ].
	self assert: (server routeRequest: (self request: 'POST /mcp?token=secret HTTP/1.1')) status equals: 401.
	"DELETE, which ends a legacy session, needs the MCP token too (the review of slice WS-MC3, m1)."
	#('' 'Authorization: Bearer secret' 'Authorization: Bearer wrong') do: [ :header |
		self assert: (server routeRequest: (self request: 'DELETE /mcp HTTP/1.1', (header isEmpty ifTrue: [ '' ] ifFalse: [ self crlf, header ]))) status equals: 401 ].
	self assert: (server routeRequest: (self request: 'POST /mcp HTTP/1.1', self crlf, 'Authorization: Bearer mcpsecret', self crlf, 'Origin: http://evil.example')) status equals: 403.
	self assert: (server routeRequest: (self request: 'POST /mcp HTTP/1.1', self crlf, 'Authorization: Bearer mcpsecret', self crlf, 'Origin: http://127.0.0.1:8799')) equals: #mcp.
	self assert: (server routeRequest: (self request: 'GET /mcp HTTP/1.1', self crlf, 'Authorization: Bearer mcpsecret')) status equals: 405.
	self assert: (server routeRequest: (self request: 'GET /?token=mcpsecret HTTP/1.1')) status equals: 403.
	self assert: (server routeRequest: (self request: 'GET /ws?token=mcpsecret HTTP/1.1')) status equals: 403.
	self assert: (server routeRequest: (self request: 'GET /?token=secret HTTP/1.1', self crlf, 'Authorization: Bearer mcpsecret')) status equals: 200.
	self assert: (self server routeRequest: (self request: 'POST /mcp HTTP/1.1', self crlf, 'Authorization: Bearer mcpsecret')) status equals: 405.
	self assert: (HttpMcpRoute token: 'mcpsecret' inbox: nil exchangeClass: Object) printString equals: 'an HttpMcpRoute'
]

{ #category : #tests }
HttpServerTest >> testUrlCarriesTheToken [
	self assert: self server url equals: 'http://127.0.0.1:8799/?token=secret'
]

{ #category : #tests }
HttpServerTest >> testHandlesAWholeHttpConnection [
	| socket written |
	socket := MemorySocket on: ('GET /web/style.css HTTP/1.1', self crlf, self host, self crlf, self crlf) utf8Encoded.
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
	socket := MemorySocket on: ('GET / HTTP/1.1', self crlf, self host, self crlf, 'Content-Length: 99999999', self crlf, self crlf) utf8Encoded.
	self server handleConnection: socket.
	self assert: (WebText does: socket written utf8Decoded startWith: 'HTTP/1.1 400 Bad Request').
	"Without the server's Host the Host rule answers first, before the body (ADR-035 D.3; slice WS-MC3's review, m7)."
	socket := MemorySocket on: ('GET / HTTP/1.1', self crlf, 'Content-Length: 99999999', self crlf, self crlf) utf8Encoded.
	self server handleConnection: socket.
	self assert: (WebText does: socket written utf8Decoded startWith: 'HTTP/1.1 403 Forbidden')
]

{ #category : #tests }
HttpServerTest >> testAnMcpRequestIsRefusedBeforeItsBodyIsRead [
	"ADR-035 D.3 (slice WS-MC3's review, m7): on /mcp the Host rule, the Origin rule and the MCP token decide before the body is read — an oversize body with a wrong Host is 403 and without the token 401, its bytes never read —, and an oversize body with the token is 413 with JSON-RPC's parse error (-32700), as manytalk mcp answers an oversize line."
	| var socket var written |
	#( #('Host: evil.example:8799' 'Authorization: Bearer mcpsecret' '403 Forbidden')
	   #('Host: 127.0.0.1:8799' 'Authorization: Bearer secret' '401 Unauthorized')
	   #('Host: 127.0.0.1:8799' 'Origin: http://evil.example' '403 Forbidden') ) do: [ :case | | refused |
		refused := MemorySocket on: ('POST /mcp HTTP/1.1', self crlf, (case at: 1), self crlf, (case at: 2), self crlf, 'Content-Length: 2000000', self crlf, self crlf) utf8Encoded.
		self mcpServer handleConnection: refused.
		self assert: (WebText does: refused written utf8Decoded startWith: 'HTTP/1.1 ', (case at: 3)) ].
	socket := MemorySocket on: ('POST /mcp HTTP/1.1', self crlf, self host, self crlf, 'Authorization: Bearer mcpsecret', self crlf, 'Content-Length: 2000000', self crlf, self crlf) utf8Encoded.
	self mcpServer handleConnection: socket.
	written := socket written utf8Decoded.
	self assert: (WebText does: written startWith: 'HTTP/1.1 413').
	self assert: (written includesSubstring: '"code":-32700').
	"The re-check of slice WS-MC3: the message keeps the error's own text, and a malformed Content-Length is 400."
	self assert: (written includesSubstring: '"message":"Parse error: request body larger than 1048576 bytes (a message is at most 1 MiB)"').
	socket := MemorySocket on: ('POST /mcp HTTP/1.1', self crlf, self host, self crlf, 'Authorization: Bearer mcpsecret', self crlf, 'Content-Length: abc', self crlf, self crlf) utf8Encoded.
	self mcpServer handleConnection: socket.
	written := socket written utf8Decoded.
	self assert: (WebText does: written startWith: 'HTTP/1.1 400 Bad Request').
	self assert: (written includesSubstring: '"message":"Parse error: malformed Content-Length"')
]

{ #category : #tests }
HttpServerTest >> testARouteThatTakesNoBodyRefusesOneBeforeReadingIt [
	"The re-check of slice WS-MC3, m8: every route but /mcp takes no body, so a GET that declares one is 400 and any other method 405, before a byte of it is read — the sockets here hold the heads alone, and a read of the declared body would end the connection unanswered. A GET with Content-Length: 0 is served."
	| server |
	server := self mcpServer.
	#( #('GET /?token=secret HTTP/1.1' 'Content-Length: 524288' '400 Bad Request')
	   #('GET /web/app.js HTTP/1.1' 'Content-Length: 524288' '400 Bad Request')
	   #('GET /nope HTTP/1.1' 'Content-Length: 1' '400 Bad Request')
	   #('GET /ws?token=secret HTTP/1.1' 'Transfer-Encoding: chunked' '400 Bad Request')
	   #('GET /web/app.js HTTP/1.1' 'Content-Length: abc' '400 Bad Request')
	   #('POST /nope HTTP/1.1' 'Content-Length: 524288' '405 Method Not Allowed')
	   #('PUT /web/app.js HTTP/1.1' 'Content-Length: 524288' '405 Method Not Allowed')
	   #('GET /web/app.js HTTP/1.1' 'Content-Length: 0' '200 OK') ) do: [ :case | | socket |
		socket := MemorySocket on: ((case at: 1), self crlf, self host, self crlf, (case at: 2), self crlf, self crlf) utf8Encoded.
		server handleConnection: socket.
		self assert: (WebText does: socket written utf8Decoded startWith: 'HTTP/1.1 ', (case at: 3)) ]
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
	self assert: session received asArray equals: #('ping me') asArray.
	self deny: socket isOpen.
	self assertEchoedOn: socket
]

{ #category : #tests }
HttpServerTest >> testAFailureIsAnsweredWithItsClassNameAlone [
	"A non-network error while serving is answered with status 500, its body the error's class name
	alone, never its text, which may tell internal detail (the review of slice WS-L1a): here the
	MessageNotUnderstood of a session class that does not understand on:."
	| handler socket written |
	handler := self handler.
	handler sessionClass: Object.
	socket := MemorySocket on: self upgradeBytes.
	self assert: (handler handleConnection: socket) isNil.
	written := socket written utf8Decoded.
	self assert: (written includesSubstring: 'HTTP/1.1 500 Internal Server Error').
	self assert: (written endsWith: 'MessageNotUnderstood').
	self deny: (written includesSubstring: 'not understood').
	self deny: socket isOpen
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
	socket := MemorySocket on: ('GET /web/style.css HTTP/1.1', self crlf, self host, self crlf, self crlf) utf8Encoded.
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
	"ADR-017 J: spawnListener binds a free loopback port — port 0, the system's choice (slice WS-J5a: a fixed port collided with another run of the suite) — and hands it to a listener actor whose turns are serving slices, under the name the processes tool shows; #stop is served between two slices, shuts the server down, and the slice queued behind it closes the actor. Nothing queued is discarded, so the actor reports nothing to its reporter, the Transcript service; afterwards every message is refused before acceptance. Once nothing refers to the terminated actor its record is reclaimed (ADR-017, M4 slice 0): the snapshot then no longer lists it, and while it does, it counts no failure."
	| server reference var row queue deadline pieces |
	server := HttpServer on: 0 token: (SessionToken withText: 'secret').
	server sessionClass: EchoSession.
	reference := server spawnListener.
	self assert: server port > 0.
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

{ #category : #support }
HttpServerTest >> sessionRecordOn: aServer handle: aHandle [
	"A record of aServer's table over no task, as accepted: makes one but without spawning (its control cell's three cells): a connection whose task has not ended."
	| control |
	control := SharedStorage size: 3 initial: nil.
	control at: 1 put: #session.
	^ aServer addConnection: (ServerConnection onHandle: aHandle control: control)
]

{ #category : #tests }
HttpServerTest >> testAttachesAPresentedSessionAndStartsANewOneOtherwise [
	"The listener's table of durable sessions (the owner's decision D42, slice WS-E9.0): a connection that presents no id, or an unknown one, becomes a new session under the next number with the id it brought; one that presents a live session's id is handed to that session — a SessionRequest #attach with its handle on the session's queue — and answered #attached, its own record left as it was. retireSession: finds a session by its front process's pid and forgets its id, which then attaches nothing (a new session); cancelConnection: forgets the id before it cancels; a full queue is #busy, and a handle no record holds #unknown."
	| server first second third fourth queue request |
	server := self server.
	first := self sessionRecordOn: server handle: 101.
	queue := SharedQueue new: 2.
	self assert: 1 equals: (server attach: nil handle: 101 queue: queue reference token: (SessionToken withText: 'firstSessionId')).
	self assert: first isSession.
	self assert: 1 equals: first number.
	second := self sessionRecordOn: server handle: 102.
	self assert: #attached equals: (server attach: 'firstSessionId' handle: 102 queue: (SharedQueue new: 2) reference token: (SessionToken withText: 'unused')).
	self deny: second isSession.
	request := queue next.
	self assert: request isAttach.
	self assert: 102 equals: request argument.
	third := self sessionRecordOn: server handle: 103.
	self assert: 2 equals: (server attach: 'unknownSessionId' handle: 103 queue: (SharedQueue new: 2) reference token: (SessionToken withText: 'thirdSessionId')).
	self assert: #(1 2) asArray equals: server sessionNumbers asArray.
	self assert: #attached equals: (server attach: 'firstSessionId' handle: 104 queue: (SharedQueue new: 2) reference token: (SessionToken withText: 'unused')).
	self assert: #attached equals: (server attach: 'firstSessionId' handle: 105 queue: (SharedQueue new: 2) reference token: (SessionToken withText: 'unused')).
	self assert: #busy equals: (server attach: 'firstSessionId' handle: 106 queue: (SharedQueue new: 2) reference token: (SessionToken withText: 'unused')).
	first control at: 2 put: 4711.
	self assert: #retired equals: (server retireSession: 4711).
	self deny: first isSession.
	self assert: #notFound equals: (server retireSession: 4711).
	fourth := self sessionRecordOn: server handle: 107.
	self assert: 3 equals: (server attach: 'firstSessionId' handle: 107 queue: (SharedQueue new: 2) reference token: (SessionToken withText: 'fourthSessionId')).
	third control at: 2 put: 4712.
	self assert: #cancelled equals: (server cancelConnection: 4712).
	self deny: third isSession.
	self assert: #unknown equals: (server attach: 'thirdSessionId' handle: 999 queue: (SharedQueue new: 2) reference token: (SessionToken withText: 'unused')).
	self assert: #(3) asArray equals: server sessionNumbers asArray
]

{ #category : #tests }
HttpServerTest >> testHandsACancelOfAnEvaluationToItsSession [
	"cancelEvaluation:, server.cancelEvaluation's listener side (D42, slice WS-E9.0): the session whose control cell's third cell holds the pid — its evaluator records it while the evaluation runs — is handed a SessionRequest #cancelEvaluation with the pid, and the answer is #cancelled; the session cancels its own evaluation (ToolSession). A pid no session's evaluation runs in is #notFound."
	| server record queue request |
	server := self server.
	record := self sessionRecordOn: server handle: 201.
	queue := SharedQueue new: 4.
	server attach: nil handle: 201 queue: queue reference token: (SessionToken withText: 'evaluatingSessionId').
	record control at: 3 put: 5151.
	self assert: 5151 equals: record evaluationPid.
	self assert: #cancelled equals: (server cancelEvaluation: 5151).
	request := queue next.
	self assert: request isCancelEvaluation.
	self assert: 5151 equals: request argument.
	self assert: #notFound equals: (server cancelEvaluation: 5152).
	record control at: 3 put: nil.
	self assert: #notFound equals: (server cancelEvaluation: 5151)
]

{ #category : #tests }
HttpServerTest >> testHandsACancelOfAnMcpWorkspacesEvaluationToTheEndpoint [
	"cancelEvaluation: for an MCP workspace's evaluation (ADR-035 C.4; WS-MC1a's departure 12, slice WS-MC1b): no connection runs it, so the pid goes on the queue the endpoint adopted when a workspace it announced holds it in its control cell's third cell, and the answer is #cancelled; a pid no workspace runs, a workspace withdrawn and a server without the endpoint's queue are #notFound, and a full queue #busy."
	| server control cancels |
	server := self server.
	control := SharedStorage size: 7 initial: nil.
	self assert: #notFound equals: (server cancelEvaluation: 6161).
	cancels := SharedQueue new: 1.
	self assert: (server adoptMcpCancels: cancels reference).
	self assert: (server addMcpWorkspace: 9 control: control).
	self assert: (server addMcpWorkspace: 9 control: control).
	self assert: #(9) asArray equals: server mcpWorkspaceNumbers.
	self assert: #notFound equals: (server cancelEvaluation: 6161).
	control at: 3 put: 6161.
	self assert: #cancelled equals: (server cancelEvaluation: 6161).
	self assert: #busy equals: (server cancelEvaluation: 6161).
	self assert: 6161 equals: cancels next.
	self assert: #notFound equals: (server cancelEvaluation: 6162).
	server removeMcpWorkspace: 9.
	self assert: #() asArray equals: server mcpWorkspaceNumbers.
	self assert: #notFound equals: (server cancelEvaluation: 6161)
]

{ #category : #tests }
HttpServerTest >> testKnowsTheNumberOfAWorkspaceByItsHandleAlsoOnceItIsClosed [
	"workspaceNumbers: the handle that the endpoint wrote into the control cell's fourth cell and the session number, oldest first, a closed workspace's too, each once; a cell that holds no handle adds nothing; and no more than workspaceNumbersLimit of them."
	| server control |
	server := self server.
	self assert: server workspaceNumbers isEmpty.
	control := SharedStorage size: 7 initial: nil.
	server addMcpWorkspace: 4 control: control.
	control at: 4 put: 'w00000000000000ab'.
	server addMcpWorkspace: 5 control: control; addMcpWorkspace: 5 control: control; removeMcpWorkspace: 5.
	self assert: { { 'w00000000000000ab'. 5 } } equals: (server workspaceNumbers collect: [ :each | each asArray ]).
	1 to: HttpServer workspaceNumbersLimit do: [ :number |
		control at: 4 put: 'w', number printString.
		server addMcpWorkspace: number + 5 control: control ].
	self assert: HttpServer workspaceNumbersLimit equals: server workspaceNumbers size.
	self assert: 'w1' equals: (server workspaceNumbers first at: 1)
]

{ #category : #tests }
HttpServerTest >> testAnUpgradePresentsItsSessionOnlyWithTheToken [
	"The session id travels as the session query parameter of the upgrade (D42, slice WS-E9.0) and is checked only after the token: a wrong token is 403 whatever id is presented, so the id grants nothing the token does not; after an upgrade with the token the handler answers the presented id, which the connection task asks the listener about."
	| server handler writer socket |
	server := self server.
	self assert: (server routeRequest: (self request: 'GET /ws?token=wrong&session=someSessionId HTTP/1.1')) status equals: 403.
	self assert: (server routeRequest: (self request: 'GET /ws?session=someSessionId HTTP/1.1')) status equals: 403.
	handler := self handler.
	handler sessionClass: EchoSession.
	self assert: handler presentedSession isNil.
	writer := ByteWriter new.
	writer nextPutUtf8: ('GET /ws?token=secret&session=someSessionId HTTP/1.1', self crlf, self host, self crlf, 'Upgrade: websocket', self crlf, 'Connection: Upgrade', self crlf, 'Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==', self crlf, 'Sec-WebSocket-Version: 13'); nextPutUtf8: self crlf; nextPutUtf8: self crlf.
	socket := MemorySocket on: writer contents.
	self assert: ((handler handleConnection: socket) isKindOf: EchoSession).
	self assert: 'someSessionId' equals: handler presentedSession
]

{ #category : #tests }
HttpServerTest >> testASessionRequestIsAValue [
	"What the listener hands a session crosses the session's SharedQueue as data (§1; ADR-021 F.7): a SessionRequest is a value, equal by content, its action and argument read back."
	| attach cancel |
	attach := SessionRequest attach: 12.
	cancel := SessionRequest cancelEvaluation: 34.
	self assert: attach isValue.
	self assert: attach equals: (SessionRequest attach: 12).
	self assert: { #attach. 12. true. false } equals: { attach action. attach argument. attach isAttach. attach isCancelEvaluation }.
	self assert: { #cancelEvaluation. 34. false. true } equals: { cancel action. cancel argument. cancel isAttach. cancel isCancelEvaluation }
]

{ #category : #tests }
HttpServerTest >> testPublishesTheSessionsActivityToItsSubscribers [
	"The listener's activity (ADR-035 K.3; slice WS-MV2): a subscribed queue gets { kind. session. role. name. wall-clock milliseconds } for a new session, an MCP workspace opened and closed, a session's note of an evaluation and a session retired, in order; a note that is no record — since slice WS-MV6 also one that is no Array of plain values — is ignored; an unsubscribed queue gets nothing more."
	| server record queue records |
	server := self server.
	queue := SharedQueue new: 16.
	server subscribeActivity: queue reference.
	record := self sessionRecordOn: server handle: 301.
	server attach: nil handle: 301 queue: (SharedQueue new: 2) reference token: (SessionToken withText: 'activitySessionId').
	server addMcpWorkspace: 7 control: #().
	server noteActivity: { #evaluationStarted. 1. #tab. nil }.
	server noteActivity: 'not a record'.
	server removeMcpWorkspace: 7.
	record control at: 2 put: 4811.
	server retireSession: 4811.
	server unsubscribeActivity: queue reference.
	server noteActivity: { #evaluationEnded. 1. #tab. nil }.
	records := OrderedCollection new.
	[ queue isEmpty ] whileFalse: [ records add: queue next ].
	self assert: #(#sessionOpened #workspaceOpened #evaluationStarted #workspaceClosed #sessionClosed) asArray equals: (records collect: [ :each | each at: 1 ]) asArray.
	self assert: #(1 7 1 7 1) asArray equals: (records collect: [ :each | each at: 2 ]) asArray.
	self assert: #(#tab #mcp #tab #mcp #tab) asArray equals: (records collect: [ :each | each at: 3 ]) asArray.
	self assert: (records allSatisfy: [ :each | (each at: 5) isInteger ])
]

{ #category : #tests }
HttpServerTest >> testAnApprovalIsAnsweredOnlyByALiveTab [
	"The browser page's approvals (ADR-035 K.4 item 6 as amended; the administrator's decision D142; slice WS-MV3b): the endpoint's approval is kept on the listener's board and told to a subscribed queue; an answer presenting no live tab's session id — another id, none — is refused and nothing is taken; a live tab's answer goes on the endpoint's queue with the tab's session number and marks the approval answered, so that a second answer is refused; an unknown approval is not found; the endpoint's settling and its stop withdraw them."
	| server answers events record number taken items |
	server := self server.
	self sessionRecordOn: server handle: 401.
	number := server attach: nil handle: 401 queue: (SharedQueue new: 2) reference token: (SessionToken withText: 'approvalTabId0000000000000000000').
	answers := SharedQueue new: 4.
	events := SharedQueue new: 8.
	server adoptMcpApprovals: answers reference.
	self deny: server showsApprovals.
	server subscribeApprovals: events reference.
	self assert: server showsApprovals.
	record := { 1. #write. 'w00000000000000ab'. 2. 'save_method'. 'Claude would replace code another writer changed last'. { 'replace'. 'keep'. 'replaces theirs'. 'theirs stays' } asReadOnlyCopy. 0. 600000. #pending. nil } asReadOnlyCopy.
	server approvalAsked: record.
	self assert: 1 equals: server pendingApprovals size.
	self assert: #refused equals: (server answerApproval: 1 decision: #yes presenting: 'notALiveTab').
	self assert: #refused equals: (server answerApproval: 1 decision: #yes presenting: nil).
	self assert: answers isEmpty.
	self assert: #notFound equals: (server answerApproval: 9 decision: #yes presenting: 'approvalTabId0000000000000000000').
	taken := server answerApproval: 1 decision: #yes presenting: 'approvalTabId0000000000000000000'.
	self assert: #taken equals: taken.
	self assert: { 1. #yes. number } equals: answers next asArray.
	self assert: #answered equals: (server pendingApprovals first at: 10).
	self assert: #answered equals: (server answerApproval: 1 decision: #no presenting: 'approvalTabId0000000000000000000').
	server approvalSettled: 1 how: #applied.
	self assert: server pendingApprovals isEmpty.
	server approvalAsked: ({ 2 }, (record copyFrom: 2 to: record size)) asReadOnlyCopy.
	server adoptMcpApprovals: nil.
	self assert: server pendingApprovals isEmpty.
	items := OrderedCollection new.
	[ events isEmpty ] whileFalse: [ items add: events next ].
	self assert: #(#asked #answered #settled #asked #settled) asArray equals: (items collect: [ :each | each at: 1 ]) asArray
]

{ #category : #tests }
HttpServerTest >> testAGrantIsGivenAndRevokedOnlyByALiveTab [
	"The grants of the administrator's decision D145 (slice WS-MV7): a grant's choice — #grant — is taken only for an approval that offers it; the endpoint's grant is kept on the board and told; a revocation presenting no live tab's session id is refused, nothing taken; a live tab's goes on the endpoint's queue as { number. #revoke. session number }; an unknown grant is not found; the endpoint's end of it and its stop withdraw them."
	| server answers events number plain grantable items |
	server := self server.
	self sessionRecordOn: server handle: 402.
	number := server attach: nil handle: 402 queue: (SharedQueue new: 2) reference token: (SessionToken withText: 'grantTabId000000000000000000000a').
	answers := SharedQueue new: 4.
	events := SharedQueue new: 16.
	server adoptMcpApprovals: answers reference.
	server subscribeApprovals: events reference.
	plain := { 1. #write. 'w00000000000000ab'. 2. 'save_method'. 'Claude would replace code another writer changed last'. { 'replace'. 'keep'. 'replaces theirs'. 'theirs stays' } asReadOnlyCopy. 0. 600000. #pending. nil } asReadOnlyCopy.
	grantable := { 2. #write. 'w00000000000000ab'. 2. 'save_method'. 'Claude would replace code another writer changed last'. { 'replace'. 'keep'. 'replaces theirs'. 'theirs stays'. 'replace, and don''t ask again for this session'. 'and asks no more' } asReadOnlyCopy. 0. 600000. #pending. nil } asReadOnlyCopy.
	server approvalAsked: plain; approvalAsked: grantable.
	self assert: #notFound equals: (server answerApproval: 1 decision: #grant presenting: 'grantTabId000000000000000000000a').
	self assert: #taken equals: (server answerApproval: 2 decision: #grant presenting: 'grantTabId000000000000000000000a').
	self assert: { 2. #grant. number } equals: answers next asArray.
	server grantGiven: { 7. 'mv7-server-session'. 2. 'browser session 1'. 0. 2 } asReadOnlyCopy.
	self assert: 1 equals: server standingGrants size.
	self assert: #refused equals: (server revokeGrant: 7 presenting: 'notALiveTab').
	self assert: #refused equals: (server revokeGrant: 7 presenting: nil).
	self assert: answers isEmpty.
	self assert: #notFound equals: (server revokeGrant: 8 presenting: 'grantTabId000000000000000000000a').
	self assert: #taken equals: (server revokeGrant: 7 presenting: 'grantTabId000000000000000000000a').
	self assert: { 7. #revoke. number } equals: answers next asArray.
	server grantEnded: 7 how: #revoked.
	self assert: server standingGrants isEmpty.
	server grantGiven: { 9. 'mv7-server-session'. 2. 'the dialog'. 0. 2 } asReadOnlyCopy.
	server adoptMcpApprovals: nil.
	self assert: server standingGrants isEmpty.
	items := OrderedCollection new.
	[ events isEmpty ] whileFalse: [ items add: events next ].
	self assert: #(#asked #asked #answered #granted #grantEnded #granted #settled #settled #grantEnded) asArray equals: (items collect: [ :each | each at: 1 ]) asArray
]
