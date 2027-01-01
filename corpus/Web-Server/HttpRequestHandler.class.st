"The request side of the HttpServer of ADR-008, shared by the acceptor's tests and by every ConnectionTask (ADR-011 H.5). I read one HTTP/1.1 request from a socket (a NetSocket, or a MemorySocket in tests) and route it: the tool page (GET / and /index.html) is served only with the session token as the token query parameter (no token, no page), the static assets under /web/ are public (the page references them without a token), GET /ws is upgraded to a WebSocket when the request carries the token and the RFC 6455 headers — the token is checked before anything else about /ws (403 before 400) —, the browser's automatic request for /favicon.ico gets 204 (there is no icon yet), and every other request is answered with an error. Ordinary responses carry the tool-page security headers and Connection: close (one request per connection); an upgrade answers the session the session class builds for the WebSocketConnection (sessionClass on: aConnection), or declines it when there is no session class. Assets come from WebAssets, embedded in the image, or, when assetsDir: names a directory (manytalk serve --assets-dir), from the files of that directory on every request, for developing the files under web/ without rebuilding the image. Bounds: a head of at most maxHeadBytes, a body of at most maxBodyBytes, headTimeoutMillis for a body or the rest of a head to arrive once its first bytes have.

I hold the token, the assets directory and the session class only — a value, a String or nil, and a class, each admissible at a task boundary — so a ConnectionTask builds its own handler from what crossed into its task, and the acceptor never shares an object with a connection.

Since slice WS-E9.0 (the administrator's decision D42; ADR-008 as amended) an upgrade request may also carry the id of the tool session its page belongs to, as the session query parameter beside the token (/ws?token=…&session=…): presentedSession answers it after the upgrade — a String or nil, never printed —, and the ConnectionTask asks the listener whether a live session presents it (HttpServer >> attach:handle:queue:token:). The id is checked only after the token: without the right token the answer stays 403, whatever id is presented, so the id grants nothing the token does not.

The Host and Origin rules and /mcp (ADR-035 C.5, D.3; slice WS-MC3). Every request — the page, the assets, /ws and /mcp — must name the server in its Host header, 127.0.0.1:<port> or localhost:<port> (port: the bound port), else it is refused 403 once its head is read, before its token and before any body: a page that DNS rebinding pointed at the loopback names its own host and fails before any token is looked at. The page itself is at home at 127.0.0.1:<port> alone: with the right token and the name localhost it is answered with a redirection there (pageHost), so that a browser presents the token to nobody else at its next connections. A /ws upgrade that carries an Origin other than the server's own (http://127.0.0.1:<port> or http://localhost:<port>; browsers send one on every upgrade) is refused 403, before its token. With an MCP route (mcpRoute:, manytalk serve --mcp) /mcp is served: an Origin other than the server's is 403 (MCP's MUST; MCP clients send none), then the MCP token, presented as Authorization: Bearer and compared in constant time, decides — a missing or wrong one, the page's token among them, is 401 with WWW-Authenticate: Bearer —; GET is 405, POST and DELETE are handed to the route's exchange class, which runs the exchange in the calling connection task. The head is read first and these refusals — Host everywhere, and on /mcp Origin, the token and the method — come before any body is read; a body above maxBodyBytes on /mcp is 413 with JSON-RPC's parse error (the review of slice WS-MC3, m7), a malformed Content-Length 400 (its re-check). Every other route takes no body: a method but GET is 405 and a GET that declares a body 400, before any of it is read (the re-check's m8). Each token opens its own routes alone: the page and /ws compare the page's token, /mcp the MCP token, so the MCP token on the page or /ws is a wrong token there (403), as the page's is on /mcp (401). Without an MCP route /mcp is no route of mine (405 for a POST, as for every path)."
Class {
	#name : #HttpRequestHandler,
	#superclass : #IdentityObject,
	#instVars : [ 'token', 'assetsDir', 'sessionClass', 'presentedSession', 'port', 'mcpRoute', 'mcpToken' ],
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
HttpRequestHandler >> port [
	"The bound port the Host and Origin rules name, or nil before it is known: then no Host is the server's, and every request is refused."
	^ port
]

{ #category : #accessing }
HttpRequestHandler >> port: anIntegerOrNil [
	port := anIntegerOrNil
]

{ #category : #accessing }
HttpRequestHandler >> mcpRoute [
	"The route of /mcp (an HttpMcpRoute) under manytalk serve --mcp, or nil: no /mcp."
	^ mcpRoute
]

{ #category : #accessing }
HttpRequestHandler >> mcpRoute: anHttpMcpRouteOrNil [
	mcpRoute := anHttpMcpRouteOrNil.
	mcpToken := anHttpMcpRouteOrNil isNil ifTrue: [ nil ] ifFalse: [ SessionToken withText: anHttpMcpRouteOrNil token ]
]

{ #category : #accessing }
HttpRequestHandler >> presentedSession [
	"The session query parameter of the request this handler upgraded — the id of the tool session the page belongs to (slice WS-E9.0) — or nil: no upgrade yet, or no id presented. Never printed or logged."
	^ presentedSession
]

{ #category : #serving }
HttpRequestHandler >> handleConnection: aSocket [
	"Serve one request on aSocket to completion: answer it and close the socket, answering nil, or upgrade it and answer the session the session class created, leaving the socket open. A failure concerns this connection only: a non-network error is answered with status 500 when the socket still works, its body the error's class name alone — never its text, which may tell internal detail (since slice WS-L1a description carries the signaller's text) —, the class read without a message to the error."
	| var session |
	session := nil.
	[ [ session := self serve: aSocket ]
		on: Error
		do: [:ex | (ex isKindOf: NetError) ifFalse: [ self respondSafely: (HttpResponse internalError: (Behavior nameOf: (Behavior classOf: ex)) asString) on: aSocket ] ] ]
		ensure: [ session isNil ifTrue: [ aSocket close ] ].
	^ session
]

{ #category : #serving }
HttpRequestHandler >> serve: aSocket [
	"Read one request from aSocket and answer it; answers the session of an upgraded connection, nil for every other outcome. The head is read first and the refusals that need no body — the Host rule, and on /mcp the Origin, the MCP token and the method (ADR-035 D.3; the review of slice WS-MC3, m7) — come before the body is read, so that no body, an oversize one among them, is read for a request that is refused anyway."
	| request refusal response |
	request := [ self readHeadFrom: aSocket ]
		on: Error
		do: [:ex |
			(ex isKindOf: NetError) ifTrue: [ ex pass ].
			self respond: (HttpResponse badRequest: ex messageText) on: aSocket.
			^ nil ].
	request isNil ifTrue: [ ^ nil ].
	refusal := self refusalBeforeBody: request.
	refusal isNil ifFalse: [
		self respond: refusal on: aSocket.
		^ nil ].
	[ self readBodyOf: request from: aSocket ]
		on: Error
		do: [:ex |
			(ex isKindOf: NetError) ifTrue: [ ex pass ].
			self respond: (self bodyRefusalOf: request text: ex messageText) on: aSocket.
			^ nil ].
	response := self routeRequest: request.
	response == #mcp ifTrue: [ ^ self serveMcp: request on: aSocket ].
	response isNil ifTrue: [ ^ self upgrade: request on: aSocket ].
	self respond: response on: aSocket.
	^ nil
]

{ #category : #serving }
HttpRequestHandler >> readRequestFrom: aSocket [
	"The next request with its body, or nil if the client closes before sending one."
	| request |
	request := self readHeadFrom: aSocket.
	request isNil ifTrue: [ ^ nil ].
	self readBodyOf: request from: aSocket.
	^ request
]

{ #category : #serving }
HttpRequestHandler >> readHeadFrom: aSocket [
	"The next request's head, its body not yet read, or nil if the client closes before sending one; an Error for a malformed or oversize head."
	| head |
	head := aSocket readUntilDoubleCrlf: self class maxHeadBytes timeout: self class headTimeoutMillis.
	head isNil ifTrue: [ ^ nil ].
	^ HttpRequest parseHead: head
]

{ #category : #serving }
HttpRequestHandler >> readBodyOf: aRequest from: aSocket [
	"Read the body aRequest's Content-Length names into it: an Error for a malformed length or one above maxBodyBytes, which is never read."
	| length |
	length := aRequest contentLength.
	length > self class maxBodyBytes ifTrue: [ ^ self error: 'request body larger than ', self class maxBodyBytes printString, ' bytes' ].
	length > 0 ifTrue: [ aRequest body: (aSocket next: length timeout: self class headTimeoutMillis) ]
]

{ #category : #routing }
HttpRequestHandler >> refusalBeforeBody: aRequest [
	"The refusal of a request that needs no body to decide, or nil: the Host rule on every route; on /mcp its Origin, its MCP token and its method (ADR-035 D.3); on every other route, which takes no body, any method but GET (405, as without a body) and a GET that declares a body (400) — so that no body is read for a route that has no use for it, whatever its length (the re-check of slice WS-MC3, m8). routeRequest: checks them again with the rest."
	(self isOwnHost: (aRequest headerAt: 'host')) ifFalse: [ ^ self routeRequest: aRequest ].
	(aRequest path = '/mcp' and: [ mcpRoute notNil ]) ifTrue: [ ^ self mcpRefusal: aRequest ].
	aRequest method = 'GET' ifFalse: [ ^ HttpResponse methodNotAllowed ].
	(self declaresBody: aRequest) ifTrue: [ ^ HttpResponse badRequest: 'a GET request takes no body' ].
	^ nil
]

{ #category : #routing }
HttpRequestHandler >> declaresBody: aRequest [
	"Whether aRequest announces a body: a Transfer-Encoding header, or a Content-Length other than 0, a malformed one among them."
	| length |
	(aRequest headerAt: 'transfer-encoding') isNil ifFalse: [ ^ true ].
	length := [ aRequest contentLength ] on: Error do: [ :error | error return: nil ].
	^ length ~= 0
]

{ #category : #routing }
HttpRequestHandler >> bodyRefusalOf: aRequest text: aString [
	"The answer to a request whose body cannot be read, aString the error's own text: a malformed Content-Length is 400, one above maxBodyBytes 413 (the re-check of slice WS-MC3); on /mcp each carries JSON-RPC's parse error (-32700), as manytalk mcp answers an oversize line, elsewhere plain text."
	| oversize status reason |
	oversize := ([ aRequest contentLength ] on: Error do: [ :error | error return: 0 ]) > self class maxBodyBytes.
	status := oversize ifTrue: [ 413 ] ifFalse: [ 400 ].
	reason := oversize ifTrue: [ 'Content Too Large' ] ifFalse: [ 'Bad Request' ].
	(aRequest path = '/mcp' and: [ mcpRoute notNil ]) ifFalse: [ ^ HttpResponse status: status reason: reason text: aString ].
	^ HttpResponse
		status: status
		reason: reason
		body: (Json render: (Dictionary new
			at: 'jsonrpc' put: '2.0';
			at: 'id' put: nil;
			at: 'error' put: (Dictionary new
				at: 'code' put: -32700;
				at: 'message' put: 'Parse error: ', aString, (oversize ifTrue: [ ' (a message is at most 1 MiB)' ] ifFalse: [ '' ]);
				yourself);
			yourself)) utf8Encoded
		contentType: 'application/json'
]

{ #category : #routing }
HttpRequestHandler >> routeRequest: aRequest [
	"The response for aRequest, nil for a valid, authenticated WebSocket upgrade of /ws, or #mcp for a request of /mcp the MCP token authenticates (ADR-035 C.5, D.3). The Host rule comes first, on every route."
	| path |
	(self isOwnHost: (aRequest headerAt: 'host')) ifFalse: [ ^ HttpResponse forbidden: 'the Host header must name this server: 127.0.0.1:<port> or localhost:<port>' ].
	path := aRequest path.
	(path = '/mcp' and: [ mcpRoute notNil ]) ifTrue: [ ^ (self mcpRefusal: aRequest) ifNil: [ #mcp ] ].
	aRequest method = 'GET' ifFalse: [ ^ HttpResponse methodNotAllowed ].
	path = '/ws' ifTrue: [ ^ self upgradeRefusal: aRequest ].
	path = '/favicon.ico' ifTrue: [ ^ HttpResponse status: 204 reason: 'No Content' ].
	(self isPagePath: path) ifTrue: [
		(token matches: (aRequest queryAt: 'token')) ifFalse: [ ^ HttpResponse forbidden ].
		(WebText lowercase: (aRequest headerAt: 'host')) = self pageHost ifFalse: [ ^ HttpResponse redirectTo: 'http://', self pageHost, '/?token=', (aRequest queryAt: 'token') ] ].
	^ self assetResponse: path
]

{ #category : #routing }
HttpRequestHandler >> pageHost [
	"Where the page is at home: the address that I listen at. A page that was opened at localhost would present its token there at every connection, and a browser asks [::1] first, where another program may listen by then; so routeRequest: sends it here before any of it has run."
	^ '127.0.0.1:', port printString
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
	"The error response for a GET /ws that must not be upgraded, or nil when it may be. An Origin other than the server's is refused first (ADR-035 D.3: browsers send one on every upgrade), then the token is checked: no token, no service."
	(self isOwnOriginOrNone: (aRequest headerAt: 'origin')) ifFalse: [ ^ HttpResponse forbidden: 'a WebSocket upgrade from another origin is refused' ].
	(token matches: (aRequest queryAt: 'token')) ifFalse: [ ^ HttpResponse forbidden ].
	aRequest isWebSocketUpgrade ifFalse: [ ^ HttpResponse badRequest: 'expected a WebSocket upgrade' ].
	^ nil
]

{ #category : #routing }
HttpRequestHandler >> mcpRefusal: aRequest [
	"The refusal of a request to /mcp, or nil when the route serves it (ADR-035 C.5, D.3): an Origin other than the server's is 403 (MCP's MUST), a missing or wrong MCP token 401 with WWW-Authenticate: Bearer — the page's token is a wrong token here —, a GET 405 (no stream of the server's own: subscriptions/listen is not offered, E.7), any method but POST and DELETE 405."
	(self isOwnOriginOrNone: (aRequest headerAt: 'origin')) ifFalse: [ ^ HttpResponse forbidden: 'a request to /mcp from another origin is refused' ].
	(mcpToken matches: (self bearerOf: aRequest)) ifFalse: [ ^ HttpResponse unauthorized ].
	(aRequest method = 'POST' or: [ aRequest method = 'DELETE' ]) ifFalse: [ ^ HttpResponse methodNotAllowed: 'POST, DELETE' text: '/mcp takes POST (and DELETE to end a legacy session)' ].
	^ nil
]

{ #category : #routing }
HttpRequestHandler >> bearerOf: aRequest [
	"The token of the request's Authorization: Bearer <token> header (the scheme in any case), or nil. Never printed."
	| value |
	value := aRequest headerAt: 'authorization'.
	value isNil ifTrue: [ ^ nil ].
	value size > 7 ifFalse: [ ^ nil ].
	(WebText lowercase: (value copyFrom: 1 to: 7)) = 'bearer ' ifFalse: [ ^ nil ].
	^ WebText trim: (value copyFrom: 8 to: value size)
]

{ #category : #routing }
HttpRequestHandler >> isOwnHost: aHostOrNil [
	"Whether a Host header names this server: 127.0.0.1:<port> or localhost:<port>, the name in any case (ADR-035 D.3, the second line against DNS rebinding). False without a header or a known port."
	| host |
	(port isNil or: [ aHostOrNil isNil ]) ifTrue: [ ^ false ].
	host := WebText lowercase: aHostOrNil.
	^ host = ('127.0.0.1:', port printString) or: [ host = ('localhost:', port printString) ]
]

{ #category : #routing }
HttpRequestHandler >> isOwnOriginOrNone: anOriginOrNil [
	"Whether a request may go on as far as its Origin header goes: none (MCP clients send none, nor do our own tests), or the server's own, http://127.0.0.1:<port> or http://localhost:<port> (ADR-035 D.3). Any other — another site's, null — is refused."
	| origin |
	anOriginOrNil isNil ifTrue: [ ^ true ].
	port isNil ifTrue: [ ^ false ].
	origin := WebText lowercase: anOriginOrNil.
	^ origin = ('http://127.0.0.1:', port printString) or: [ origin = ('http://localhost:', port printString) ]
]

{ #category : #serving }
HttpRequestHandler >> serveMcp: aRequest on: aSocket [
	"Run the exchange of a request the MCP route serves, in the calling connection task (ADR-035 C.5): the route's exchange class hands its message to the endpoint and writes the reply, a JSON object or an event stream, on aSocket. Answers nil: the socket is closed afterwards."
	mcpRoute exchangeClass serve: aRequest on: aSocket route: mcpRoute port: port.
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
