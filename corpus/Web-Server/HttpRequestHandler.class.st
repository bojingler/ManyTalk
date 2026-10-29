"The request side of the HttpServer of ADR-008, shared by the acceptor's tests and by every ConnectionTask (ADR-011 H.5). I read one HTTP/1.1 request from a socket (a NetSocket, or a MemorySocket in tests) and route it: the tool page (GET / and /index.html) is served only with the session token as the token query parameter (no token, no page), the static assets under /web/ are public (the page references them without a token), GET /ws is upgraded to a WebSocket when the request carries the token and the RFC 6455 headers — the token is checked before anything else about /ws (403 before 400) —, the browser's automatic request for /favicon.ico gets 204 (there is no icon yet), and every other request is answered with an error. Ordinary responses carry the tool-page security headers and Connection: close (one request per connection); an upgrade answers the session the session class builds for the WebSocketConnection (sessionClass on: aConnection), or declines it when there is no session class. Assets come from WebAssets, embedded in the image, or, when assetsDir: names a directory (manytalk serve --assets-dir), from the files of that directory on every request, for developing the files under web/ without rebuilding the image. Bounds: a head of at most maxHeadBytes, a body of at most maxBodyBytes, headTimeoutMillis for a body or the rest of a head to arrive once its first bytes have.

I hold the token, the assets directory and the session class only — a value, a String or nil, and a class, each admissible at a task boundary — so a ConnectionTask builds its own handler from what crossed into its task, and the acceptor never shares an object with a connection.

Since slice WS-E9.0 (the owner's decision D42; ADR-008 as amended) an upgrade request may also carry the id of the tool session its page belongs to, as the session query parameter beside the token (/ws?token=…&session=…): presentedSession answers it after the upgrade — a String or nil, never printed —, and the ConnectionTask asks the listener whether a live session presents it (HttpServer >> attach:handle:queue:token:). The id is checked only after the token: without the right token the answer stays 403, whatever id is presented, so the id grants nothing the token does not."
Class {
	#name : #HttpRequestHandler,
	#superclass : #IdentityObject,
	#instVars : [ 'token', 'assetsDir', 'sessionClass', 'presentedSession' ],
	#category : 'Web-Server'
}

{ #category : #'instance creation' }
HttpRequestHandler class >> token: aSessionToken [
	"A handler checking aSessionToken, serving the embedded assets and declining upgrades until a session class is set."
	^ self basicNew setToken: aSessionToken
]

{ #category : #constants }
HttpRequestHandler class >> headTimeoutMillis [
	"How long a connection may take to send its request head once its first bytes have arrived, and how long a request body may take to arrive."
	^ 10000
]

{ #category : #constants }
HttpRequestHandler class >> maxHeadBytes [
	^ 16384
]

{ #category : #constants }
HttpRequestHandler class >> maxBodyBytes [
	^ 1048576
]

{ #category : #initialization }
HttpRequestHandler >> setToken: aSessionToken [
	token := aSessionToken
]

{ #category : #accessing }
HttpRequestHandler >> token [
	^ token
]

{ #category : #accessing }
HttpRequestHandler >> assetsDir [
	"The directory the assets are served from instead of the embedded WebAssets, or nil."
	^ assetsDir
]

{ #category : #accessing }
HttpRequestHandler >> assetsDir: aPathStringOrNil [
	"Serve the files of the directory named by aPathStringOrNil (absolute, as the host resolved it) instead of the embedded assets; nil restores the embedded ones. The host grants the image read access to that directory only (SystemFile)."
	assetsDir := aPathStringOrNil
]

{ #category : #accessing }
HttpRequestHandler >> sessionClass [
	"The class whose on: builds the session of an authenticated WebSocketConnection (ToolSession for the tools, EchoSession in tests), or nil to decline every upgrade."
	^ sessionClass
]

{ #category : #accessing }
HttpRequestHandler >> sessionClass: aClassOrNil [
	"The session class: its class-side on: receives each authenticated WebSocketConnection and answers the session, an object answering run (serve until the connection ends), step (handle one message, false once done), listener: (the listener actor's reference, for the server.stop operation; an echo session ignores it) and close. A class is a protocol object that crosses into every connection task; nil declines every upgrade."
	sessionClass := aClassOrNil
]

{ #category : #accessing }
HttpRequestHandler >> presentedSession [
	"The session query parameter of the request this handler upgraded — the id of the tool session the page belongs to (slice WS-E9.0) — or nil: no upgrade yet, or no id presented. Never printed or logged."
	^ presentedSession
]

{ #category : #serving }
HttpRequestHandler >> handleConnection: aSocket [
	"Serve one request on aSocket to completion: answer it and close the socket, answering nil, or upgrade it and answer the session the session class created, leaving the socket open. A failure concerns this connection only: a non-network error is answered with status 500 when the socket still works."
	| var session |
	session := nil.
	[ [ session := self serve: aSocket ]
		on: Error
		do: [:ex | (ex isKindOf: NetError) ifFalse: [ self respondSafely: (HttpResponse internalError: ex description) on: aSocket ] ] ]
		ensure: [ session isNil ifTrue: [ aSocket close ] ].
	^ session
]

{ #category : #serving }
HttpRequestHandler >> serve: aSocket [
	"Read one request from aSocket and answer it; answers the session of an upgraded connection, nil for every other outcome."
	| request response |
	request := [ self readRequestFrom: aSocket ]
		on: Error
		do: [:ex |
			(ex isKindOf: NetError) ifTrue: [ ex pass ].
			self respond: (HttpResponse badRequest: ex description) on: aSocket.
			^ nil ].
	request isNil ifTrue: [ ^ nil ].
	response := self routeRequest: request.
	response isNil ifTrue: [ ^ self upgrade: request on: aSocket ].
	self respond: response on: aSocket.
	^ nil
]

{ #category : #serving }
HttpRequestHandler >> readRequestFrom: aSocket [
	"The next request with its body, or nil if the client closes before sending one."
	| head request length |
	head := aSocket readUntilDoubleCrlf: self class maxHeadBytes timeout: self class headTimeoutMillis.
	head isNil ifTrue: [ ^ nil ].
	request := HttpRequest parseHead: head.
	length := request contentLength.
	length > self class maxBodyBytes ifTrue: [ ^ self error: 'request body larger than ', self class maxBodyBytes printString, ' bytes' ].
	length > 0 ifTrue: [ request body: (aSocket next: length timeout: self class headTimeoutMillis) ].
	^ request
]

{ #category : #routing }
HttpRequestHandler >> routeRequest: aRequest [
	"The response for aRequest, or nil for a valid, authenticated WebSocket upgrade of /ws."
	| path |
	aRequest method = 'GET' ifFalse: [ ^ HttpResponse methodNotAllowed ].
	path := aRequest path.
	path = '/ws' ifTrue: [ ^ self upgradeRefusal: aRequest ].
	path = '/favicon.ico' ifTrue: [ ^ HttpResponse status: 204 reason: 'No Content' ].
	((self isPagePath: path) and: [ (token matches: (aRequest queryAt: 'token')) not ]) ifTrue: [ ^ HttpResponse forbidden ].
	^ self assetResponse: path
]

{ #category : #routing }
HttpRequestHandler >> isPagePath: aPath [
	"Whether aPath is the tool page, which opens only with the session token."
	^ aPath = '/' or: [ aPath = '/index.html' ]
]

{ #category : #routing }
HttpRequestHandler >> assetResponse: aPath [
	"The asset served for aPath with the tool-page security headers, or 404."
	| bytes |
	bytes := self assetAt: aPath.
	bytes isNil ifTrue: [ ^ HttpResponse notFound ].
	^ HttpResponse ok: bytes contentType: (WebAssets contentTypeFor: aPath)
]

{ #category : #routing }
HttpRequestHandler >> assetAt: aPath [
	"The bytes served for aPath: from the embedded WebAssets, or from the file of the same name in assetsDir when one is set; nil when nothing is served for aPath. Only the paths of the asset table are ever read, so a request cannot name a file."
	| fileName |
	assetsDir isNil ifTrue: [ ^ WebAssets at: aPath ].
	fileName := WebAssets fileNameFor: aPath.
	fileName isNil ifTrue: [ ^ nil ].
	^ SystemFile read: assetsDir, '/', fileName
]

{ #category : #routing }
HttpRequestHandler >> upgradeRefusal: aRequest [
	"The error response for a GET /ws that must not be upgraded, or nil when it may be. The token is checked first: no token, no service."
	(token matches: (aRequest queryAt: 'token')) ifFalse: [ ^ HttpResponse forbidden ].
	aRequest isWebSocketUpgrade ifFalse: [ ^ HttpResponse badRequest: 'expected a WebSocket upgrade' ].
	^ nil
]

{ #category : #serving }
HttpRequestHandler >> upgrade: aRequest on: aSocket [
	"Complete the handshake and answer the session the session class creates for the connection; without a session class (or when it answers nil) the connection is closed."
	| connection session |
	presentedSession := aRequest queryAt: 'session'.
	connection := WebSocketConnection upgrade: aSocket request: aRequest.
	session := sessionClass isNil ifTrue: [ nil ] ifFalse: [ sessionClass on: connection ].
	session isNil ifTrue: [ connection close ].
	^ session
]

{ #category : #serving }
HttpRequestHandler >> respond: aResponse on: aSocket [
	aSocket write: aResponse asBytes.
	aSocket shutdown
]

{ #category : #serving }
HttpRequestHandler >> respondSafely: aResponse on: aSocket [
	"Respond if the socket still works; a connection that is already gone is not an error."
	[ self respond: aResponse on: aSocket ] on: NetError do: [:ex | nil ]
]
