"The HTTP/1.1 and WebSocket server of ADR-008, bound to 127.0.0.1. It serves the browser tool page (GET / and /index.html, which require the session token as the token query parameter: no token, no page), the static assets under /web/ (public, since the page references them without a token), and upgrades GET /ws to a WebSocket when the request carries the token and the RFC 6455 headers; the token is checked before anything else about /ws (403 before 400). The browser's automatic request for /favicon.ico gets 204 (there is no icon yet); every other request is answered with an error. One request per connection: ordinary responses say Connection: close. Assets come from WebAssets, embedded in the image, or, when assetsDir: names a directory (manytalk serve --assets-dir), from the files of that directory on every request, for developing the files under web/ without rebuilding the image.

Process model in M1, an interim recorded in ADR-008: one logical process runs the whole server cooperatively. run polls the listener with a short timeout and gives every connection in its table a turn whenever input is waiting (NetSocket>>poll:): a connection whose request head has arrived is served to completion; an upgraded connection carries a session (the object the onWebSocket: block answers, a ToolSession for the tools), which is stepped one message at a time until it reports that it is done. A connection that sends nothing for headTimeoutMillis is dropped. Nothing blocks the server for longer than a poll slice unless a peer stalls in the middle of a request or a frame, which the same timeout bounds; an evaluation that does not return blocks the server, since there is no second process to run it in. M2 gives every connection its own Task and M3 makes the listener and the sessions actors; only run, serveConnections and the connection table change then."
Class {
	#name : #HttpServer,
	#superclass : #Object,
	#instVars : [ 'port', 'listener', 'token', 'webSocketHandler', 'running', 'assetsDir', 'connections' ],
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
	"How long one poll of the listener or of a connection waits while connections are open: the latency with which the server notices input on another connection."
	^ 10
]

{ #category : #constants }
HttpServer class >> headTimeoutMillis [
	"How long a connection may take to send its request head, and how long a request body or the rest of a frame may take to arrive."
	^ 10000
]

{ #category : #constants }
HttpServer class >> maxHeadBytes [
	^ 16384
]

{ #category : #constants }
HttpServer class >> maxBodyBytes [
	^ 1048576
]

{ #category : #initialization }
HttpServer >> setPort: aPort token: aSessionToken [
	port := aPort.
	token := aSessionToken.
	running := false.
	connections := OrderedCollection new.
	webSocketHandler := [:connection | nil]
]

{ #category : #accessing }
HttpServer >> port [
	"The configured port, or the bound one once started."
	^ port
]

{ #category : #accessing }
HttpServer >> token [
	^ token
]

{ #category : #accessing }
HttpServer >> url [
	"The URL that opens the tool page: 127.0.0.1, the port, and the session token as the query parameter. The one place the token appears in clear; manytalk serve prints it once."
	^ token urlForPort: port
]

{ #category : #accessing }
HttpServer >> assetsDir [
	"The directory the assets are served from instead of the embedded WebAssets, or nil."
	^ assetsDir
]

{ #category : #accessing }
HttpServer >> assetsDir: aPathStringOrNil [
	"Serve the files of the directory named by aPathStringOrNil (absolute, as the host resolved it) instead of the embedded assets; nil restores the embedded ones. The host grants the image read access to that directory only (SystemFile)."
	assetsDir := aPathStringOrNil
]

{ #category : #accessing }
HttpServer >> onWebSocket: aOneArgumentBlock [
	"The block receives each authenticated WebSocketConnection and answers the session that handles its messages: an object answering step (handle one message, false once done) and close. A block answering nil declines the connection."
	webSocketHandler := aOneArgumentBlock
]

{ #category : #accessing }
HttpServer >> connectionCount [
	"How many connections, with or without a session, the table holds."
	^ connections size
]

{ #category : #accessing }
HttpServer >> sessionCount [
	"How many of the connections have been upgraded and carry a session."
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
	"Serve until stop is called, or until the process is ended from outside (manytalk serve ends on Ctrl-C): bind if not yet started, then repeat serveOnce. The listener and every connection are closed on the way out, whatever ends the loop."
	self start.
	running := true.
	[ [ running ] whileTrue: [ self serveOnce ] ] ensure: [ self shutDown ]
]

{ #category : #lifecycle }
HttpServer >> serveOnce [
	"One turn of the server: accept a connection if one arrives within the wait, then give every connection with input its turn."
	self acceptOne.
	self serveConnections
]

{ #category : #lifecycle }
HttpServer >> stop [
	"Make run return after its current turn."
	running := false
]

{ #category : #lifecycle }
HttpServer >> shutDown [
	"Close every connection and the listener."
	connections do: [:each | each close].
	connections := OrderedCollection new.
	listener isNil ifFalse: [
		listener close.
		listener := nil ]
]

{ #category : #announcing }
HttpServer >> announceOn: aTranscript [
	"Print the URL with the session token once, for a server started from Smalltalk (WebTools serve); manytalk serve prints url itself."
	token announceOn: aTranscript port: port
]

{ #category : #accepting }
HttpServer >> acceptWaitMillis [
	"How long acceptOne waits: the full accept timeout while nothing is open, one poll slice otherwise, so that open connections are served promptly."
	^ connections isEmpty
		ifTrue: [ self class acceptTimeoutMillis ]
		ifFalse: [ self class pollTimeoutMillis ]
]

{ #category : #accepting }
HttpServer >> acceptOne [
	"Accept the next connection if one arrives in time, and register it."
	| socket |
	socket := listener acceptTimeout: self acceptWaitMillis.
	socket isNil ifFalse: [ self accepted: socket ]
]

{ #category : #accepting }
HttpServer >> accepted: aSocket [
	"Register a freshly accepted connection; serveConnections gives it a turn once its request arrives."
	connections add: (ServerConnection on: aSocket at: SystemClock monotonicMillis)
]

{ #category : #serving }
HttpServer >> serveConnections [
	"Give every connection with input waiting its turn: a connection without a session is served its request (which may give it a session), a session is stepped one message. A connection without a session that stays silent for the head timeout is dropped; a session that is done is forgotten."
	| now |
	connections isEmpty ifTrue: [ ^ self ].
	now := SystemClock monotonicMillis.
	connections copy do: [:each | self serveConnection: each at: now]
]

{ #category : #serving }
HttpServer >> serveConnection: aServerConnection at: nowMillis [
	"One turn for aServerConnection, nowMillis being the monotonic clock."
	(self hasInput: aServerConnection socket) ifFalse: [
		(aServerConnection hasSession not and: [ aServerConnection isOverdueAt: nowMillis after: self class headTimeoutMillis ])
			ifTrue: [ self forget: aServerConnection ].
		^ self ].
	aServerConnection hasSession
		ifTrue: [ aServerConnection session step ifFalse: [ self forget: aServerConnection ] ]
		ifFalse: [ self handleRequestOn: aServerConnection ]
]

{ #category : #serving }
HttpServer >> hasInput: aSocket [
	"Whether aSocket has input waiting or was closed by its peer. A socket whose poll fails counts as having input, so that serving it discovers the failure and closes it."
	^ [ aSocket poll: self class pollTimeoutMillis ] on: NetError do: [:ex | true ]
]

{ #category : #serving }
HttpServer >> forget: aServerConnection [
	"Drop aServerConnection from the table and close it."
	connections remove: aServerConnection ifAbsent: [ nil ].
	aServerConnection close
]

{ #category : #serving }
HttpServer >> handleRequestOn: aServerConnection [
	"Serve the request waiting on aServerConnection: a response closes the connection and drops it from the table, an upgrade gives it its session."
	| session |
	session := self handleConnection: aServerConnection socket.
	session isNil
		ifTrue: [ connections remove: aServerConnection ifAbsent: [ nil ] ]
		ifFalse: [ aServerConnection session: session ]
]

{ #category : #serving }
HttpServer >> handleConnection: aSocket [
	"Serve one request on aSocket to completion: answer it and close the socket, answering nil, or upgrade it and answer the session the handler created, leaving the socket open. A failure concerns this connection only: a non-network error is answered with status 500 when the socket still works."
	| session |
	session := nil.
	[ [ session := self serve: aSocket ]
		on: Error
		do: [:ex | (ex isKindOf: NetError) ifFalse: [ self respondSafely: (HttpResponse internalError: ex description) on: aSocket ] ] ]
		ensure: [ session isNil ifTrue: [ aSocket close ] ].
	^ session
]

{ #category : #serving }
HttpServer >> serve: aSocket [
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
HttpServer >> readRequestFrom: aSocket [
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
HttpServer >> routeRequest: aRequest [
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
HttpServer >> isPagePath: aPath [
	"Whether aPath is the tool page, which opens only with the session token."
	^ aPath = '/' or: [ aPath = '/index.html' ]
]

{ #category : #routing }
HttpServer >> assetResponse: aPath [
	"The asset served for aPath with the tool-page security headers, or 404."
	| bytes |
	bytes := self assetAt: aPath.
	bytes isNil ifTrue: [ ^ HttpResponse notFound ].
	^ HttpResponse ok: bytes contentType: (WebAssets contentTypeFor: aPath)
]

{ #category : #routing }
HttpServer >> assetAt: aPath [
	"The bytes served for aPath: from the embedded WebAssets, or from the file of the same name in assetsDir when one is set; nil when nothing is served for aPath. Only the paths of the asset table are ever read, so a request cannot name a file."
	| fileName |
	assetsDir isNil ifTrue: [ ^ WebAssets at: aPath ].
	fileName := WebAssets fileNameFor: aPath.
	fileName isNil ifTrue: [ ^ nil ].
	^ SystemFile read: assetsDir, '/', fileName
]

{ #category : #routing }
HttpServer >> upgradeRefusal: aRequest [
	"The error response for a GET /ws that must not be upgraded, or nil when it may be. The token is checked first: no token, no service."
	(token matches: (aRequest queryAt: 'token')) ifFalse: [ ^ HttpResponse forbidden ].
	aRequest isWebSocketUpgrade ifFalse: [ ^ HttpResponse badRequest: 'expected a WebSocket upgrade' ].
	^ nil
]

{ #category : #serving }
HttpServer >> upgrade: aRequest on: aSocket [
	"Complete the handshake and answer the session the handler creates for the connection; a handler that declines (answers nil) closes it."
	| connection session |
	connection := WebSocketConnection upgrade: aSocket request: aRequest.
	session := webSocketHandler value: connection.
	session isNil ifTrue: [ connection close ].
	^ session
]

{ #category : #serving }
HttpServer >> respond: aResponse on: aSocket [
	aSocket write: aResponse asBytes.
	aSocket shutdown
]

{ #category : #serving }
HttpServer >> respondSafely: aResponse on: aSocket [
	"Respond if the socket still works; a connection that is already gone is not an error."
	[ self respond: aResponse on: aSocket ] on: NetError do: [:ex | nil ]
]
