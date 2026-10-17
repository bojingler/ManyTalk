"The HTTP/1.1 and WebSocket server of ADR-008, bound to 127.0.0.1. It serves the embedded tool assets (WebAssets) for GET requests, upgrades GET /ws to a WebSocket when the request carries the session token and the RFC 6455 headers, and hands the connection to the block given with onWebSocket:. Every other request is answered with an error and the connection closes after one response. handleConnection: serves one connection to completion: in M1 run calls it synchronously after each accept, in M2 the listener process starts a Task per connection running it, so it uses nothing but the socket it is given."
Class {
	#name : #HttpServer,
	#superclass : #Object,
	#instVars : [ 'port', 'listener', 'token', 'webSocketHandler', 'running' ],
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
	"How long run waits for a connection before checking whether it was stopped."
	^ 1000
]

{ #category : #constants }
HttpServer class >> headTimeoutMillis [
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
	webSocketHandler := [:connection | connection close]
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
HttpServer >> onWebSocket: aOneArgumentBlock [
	"The block receives each authenticated WebSocketConnection and returns when the connection is done."
	webSocketHandler := aOneArgumentBlock
]

{ #category : #testing }
HttpServer >> isRunning [
	^ running
]

{ #category : #lifecycle }
HttpServer >> start [
	"Bind the listener and print the URL with the session token once."
	listener := NetListener on: port.
	port := listener port.
	token announceOn: Transcript port: port
]

{ #category : #lifecycle }
HttpServer >> run [
	"Serve connections until stop is called. M1 handles each connection to completion before accepting the next."
	self start.
	running := true.
	[ [ running ] whileTrue: [ self serveOne ] ] ensure: [ self shutDown ]
]

{ #category : #lifecycle }
HttpServer >> serveOne [
	"Accept one connection, if one arrives in time, and serve it."
	| socket |
	socket := listener acceptTimeout: self class acceptTimeoutMillis.
	socket isNil ifFalse: [ self handleConnection: socket ]
]

{ #category : #lifecycle }
HttpServer >> stop [
	running := false
]

{ #category : #lifecycle }
HttpServer >> shutDown [
	listener isNil ifFalse: [
		listener close.
		listener := nil ]
]

{ #category : #serving }
HttpServer >> handleConnection: aSocket [
	"Serve one connection to completion and close it; a failure concerns this connection only."
	[ [ self serve: aSocket ]
		on: Error
		do: [:ex | (ex isKindOf: NetError) ifFalse: [ self respondSafely: (HttpResponse internalError: ex description) on: aSocket ] ] ]
		ensure: [ aSocket close ]
]

{ #category : #serving }
HttpServer >> serve: aSocket [
	| request response |
	request := [ self readRequestFrom: aSocket ]
		on: Error
		do: [:ex |
			(ex isKindOf: NetError) ifTrue: [ ex pass ].
			^ self respond: (HttpResponse badRequest: ex description) on: aSocket ].
	request isNil ifTrue: [ ^ self ].
	response := self routeRequest: request.
	response isNil ifTrue: [ ^ self upgrade: request on: aSocket ].
	self respond: response on: aSocket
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
	| asset |
	aRequest method = 'GET' ifFalse: [ ^ HttpResponse methodNotAllowed ].
	aRequest path = '/ws' ifTrue: [ ^ self upgradeRefusal: aRequest ].
	asset := WebAssets at: aRequest path.
	asset isNil ifTrue: [ ^ HttpResponse notFound ].
	^ HttpResponse ok: asset contentType: (WebAssets contentTypeFor: aRequest path)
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
	"Complete the handshake and run the WebSocket handler until the connection is done."
	| connection |
	connection := WebSocketConnection upgrade: aSocket request: aRequest.
	[ webSocketHandler value: connection ] ensure: [ connection close ]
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
