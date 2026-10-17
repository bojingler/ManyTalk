"Routing and whole connections of HttpServer over a MemorySocket: assets, errors, the token check on /ws, and a complete upgrade with the handler echoing a message."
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
HttpServerTest >> request: aString [
	^ HttpRequest parseHead: aString utf8Encoded
]

{ #category : #support }
HttpServerTest >> upgradeHead [
	^ 'GET /ws?token=secret HTTP/1.1', self crlf, 'Host: 127.0.0.1', self crlf, 'Upgrade: websocket', self crlf, 'Connection: Upgrade', self crlf, 'Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==', self crlf, 'Sec-WebSocket-Version: 13'
]

{ #category : #tests }
HttpServerTest >> testServesTheIndexPage [
	| response |
	response := self server routeRequest: (self request: 'GET / HTTP/1.1').
	self assert: response status equals: 200.
	self assert: (response headerAt: 'Content-Type') equals: 'text/html; charset=utf-8'.
	self assert: response body equals: WebAssets indexHtml.
	self assert: (WebText does: response body utf8Decoded startWith: '<!doctype html>').
	self assert: (response headerAt: 'Content-Security-Policy') equals: HttpResponse contentSecurityPolicy.
	self assert: (response headerAt: 'Cache-Control') equals: 'no-store'.
	self assert: (self server routeRequest: (self request: 'GET /index.html HTTP/1.1')) body equals: WebAssets indexHtml.
	self assert: (self server routeRequest: (self request: 'GET /?x=1 HTTP/1.1')) status equals: 200
]

{ #category : #tests }
HttpServerTest >> testServesScriptsAndStyles [
	| response |
	response := self server routeRequest: (self request: 'GET /web/app.js HTTP/1.1').
	self assert: response status equals: 200.
	self assert: (response headerAt: 'Content-Type') equals: 'text/javascript; charset=utf-8'.
	self assert: response body equals: WebAssets appJs.
	response := self server routeRequest: (self request: 'GET /web/style.css HTTP/1.1').
	self assert: (response headerAt: 'Content-Type') equals: 'text/css; charset=utf-8'.
	self assert: response body equals: WebAssets styleCss.
	self assert: (self server routeRequest: (self request: 'GET /web/mt-transcript.js HTTP/1.1')) body equals: WebAssets mtTranscriptJs.
	self assert: (self server routeRequest: (self request: 'GET /web/mt-workspace.js HTTP/1.1')) body equals: WebAssets mtWorkspaceJs
]

{ #category : #tests }
HttpServerTest >> testUnknownPathsAndMethods [
	self assert: (self server routeRequest: (self request: 'GET /nope HTTP/1.1')) status equals: 404.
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
HttpServerTest >> testHandlesAWholeHttpConnection [
	| socket written |
	socket := MemorySocket on: ('GET /web/style.css HTTP/1.1', self crlf, 'Host: 127.0.0.1', self crlf, self crlf) utf8Encoded.
	self server handleConnection: socket.
	written := socket written.
	self assert: (WebText does: written utf8Decoded startWith: 'HTTP/1.1 200 OK').
	self assert: (written copyFrom: written size - WebAssets styleCss size + 1 to: written size) equals: WebAssets styleCss.
	self deny: socket isOpen
]

{ #category : #tests }
HttpServerTest >> testAnswersBadRequestsAndSilentClients [
	| socket |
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
HttpServerTest >> testUpgradesAndRunsTheHandler [
	| writer socket server received reply |
	writer := ByteWriter new.
	writer nextPutUtf8: self upgradeHead; nextPutUtf8: self crlf; nextPutUtf8: self crlf.
	writer nextPutAll: ((WebSocketFrame text: 'ping me') maskedWith: #[1 2 3 4]) encode.
	writer nextPutAll: ((WebSocketFrame close: 1000 reason: '') maskedWith: #[1 2 3 4]) encode.
	socket := MemorySocket on: writer contents.
	server := self server.
	received := OrderedCollection new.
	server onWebSocket: [:connection | | message |
		[ (message := connection receiveMessage) isNil ] whileFalse: [
			received add: message text.
			connection sendText: 'echo: ', message text ] ].
	server handleConnection: socket.
	self assert: received asArray equals: #('ping me').
	self deny: socket isOpen.
	reply := MemorySocket on: socket written.
	self assert: (WebText does: (reply readUntilDoubleCrlf: 100000 timeout: nil) utf8Decoded startWith: 'HTTP/1.1 101 Switching Protocols').
	self assert: (reply next: 15 timeout: nil) equals: #[129 13], 'echo: ping me' utf8Encoded.
	self assert: (reply next: 4 timeout: nil) equals: #[136 2 3 232].
	self assert: reply atEnd
]
