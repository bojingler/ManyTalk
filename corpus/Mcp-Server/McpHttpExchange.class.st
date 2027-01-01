"One exchange of /mcp under manytalk serve --mcp (ADR-035 C.5, D.3, E.4; slice WS-MC3), run in the connection task that read the request, after HttpRequestHandler checked its Host, its Origin and the MCP token. I read the body — one JSON-RPC request or notification, at most the handler's 1 MiB —, check it and its protocol headers, hand it to the endpoint's inbox (an McpHttpItem with a fresh reply queue of my own, whose one consumer I am) and wait for the reply on that queue while I poll the socket, then write it: a single JSON object, or — once a notification of the request (its progress) comes before the response and the client accepts text/event-stream — a Server-Sent Events stream of those notifications and then the response (X-Accel-Buffering: no), the connection closed at its end. A notification is answered 202.

The checks before anything is handed on: a body that is no JSON is 400 with -32700, a batch or a response 400 with -32600 — but for a legacy session's response to the endpoint's elicitation/create, handed on as a notification and answered 202 (since slice WS-MV3; serveResponse:).

The tasks extension's tasks/get, tasks/update and tasks/cancel name their task in Mcp-Name (since slice WS-MV3, SEP-2663). A modern request — its params._meta carries io.modelcontextprotocol/protocolVersion, or its MCP-Protocol-Version header names a modern revision — must carry MCP-Protocol-Version equal to the body's revision, Mcp-Method equal to its method and, for tools/call, resources/read and prompts/get, Mcp-Name equal to params.name or params.uri (decoded from its =?base64?…?= form), each in visible ASCII: else 400 with HeaderMismatch (-32020, 2026-07-28's Server Validation). A legacy request — the 2025-11-25 and 2025-06-18 revisions, served in a legacy session (C.2) — opens its session with initialize, whose response carries the Mcp-Session-Id the carrier minted (McpEndpoint >> mintLegacySession), and names it on every later request: without it a request is 400, with one the endpoint does not hold 404, as that revision says; its MCP-Protocol-Version, when sent, must be a revision served (else 400). DELETE with the session's id ends it (200; 404 for one not held).

The reply's status: a modern response whose error is -32601 (method not found) is 404, one whose error is HeaderMismatch or UnsupportedProtocolVersionError 400, as 2026-07-28 asks; every other response is 200, the legacy era's always.

Cancellation (C.5, E.4): under the modern revision the client's closing of its response stream cancels the request — I read the end of the input while I wait and put #cancel on the inbox, and the endpoint cancels the call and sends nothing more for it; under the legacy one a disconnect is no cancellation (#gone: the call goes on, its reply dropped), and notifications/cancelled, a POST of its own, cancels. A call the endpoint gives up for its client's cancel ends my wait with 202 and no body — the client ignores what follows its cancel, and nothing JSON-RPC answers the call (#ended) —, a stream begun just ends; the end of serving while I wait is 503 and an endpoint that failed on my message 500, each with JSON-RPC's internal error (-32603) and the request's id (#stopped, #failed; the review of slice WS-MC3, m5). I never print the token, a session id or a message.

The reply queue is a quick one, for one producer and one consumer: I make it for one exchange in my connection's task and read it there, and its reference goes with the item to the endpoint, whose carrier (McpHttp >> put:on:) alone puts."
Class {
	#name : #McpHttpExchange,
	#superclass : #IdentityObject,
	#instVars : [ 'request', 'socket', 'route', 'port', 'reply', 'exchange', 'session', 'minted', 'streaming', 'streams', 'modern', 'finished', 'requestId' ],
	#category : 'Mcp-Server'
}

{ #category : #'instance creation' }
McpHttpExchange class >> serve: anHttpRequest on: aSocket route: anHttpMcpRoute port: aPort [
	"Run the exchange of anHttpRequest (POST or DELETE on /mcp, its token checked) on aSocket in the calling connection task. Answers nil."
	(self basicNew setRequest: anHttpRequest socket: aSocket route: anHttpMcpRoute port: aPort) serve.
	^ nil
]

{ #category : #constants }
McpHttpExchange class >> endOfServing [
	"What the listener's stop puts on the endpoint's inbox (HttpServer >> endMcp): the end of serving."
	^ McpHttpItem kind: #end
]

{ #category : #constants }
McpHttpExchange class >> replyCapacity [
	"How many items an exchange's reply queue holds: a progress notification every five seconds, the response and the marks; I take each within a poll."
	^ 64
]

{ #category : #constants }
McpHttpExchange class >> namedMethods [
	"The methods whose Mcp-Name header mirrors params.name or params.uri (2026-07-28's Standard Request Headers), and since slice WS-MV3 the tasks extension's, whose Mcp-Name mirrors params.taskId (SEP-2663, Streamable HTTP: Routing Headers)."
	^ #('tools/call' 'resources/read' 'prompts/get' 'tasks/get' 'tasks/update' 'tasks/cancel')
]

{ #category : #constants }
McpHttpExchange class >> headerMismatchCode [
	"HeaderMismatch, 2026-07-28's Server Validation."
	^ -32020
]

{ #category : #constants }
McpHttpExchange class >> longestWaitMillis [
	"The longest I wait for a reply: the endpoint bounds every call far below it (E.4: 240 s over HTTP and the run's margins), so only an endpoint that no longer serves meets it."
	^ 900000
]

{ #category : #initialization }
McpHttpExchange >> setRequest: anHttpRequest socket: aSocket route: anHttpMcpRoute port: aPort [
	request := anHttpRequest.
	socket := aSocket.
	route := anHttpMcpRoute.
	port := aPort.
	streaming := false.
	finished := false.
	modern := false.
	streams := WebText includesToken: 'text/event-stream' in: (request headerAt: 'accept')
]

{ #category : #serving }
McpHttpExchange >> serve [
	"A DELETE ends a legacy session; a POST is one message."
	request method = 'DELETE' ifTrue: [ ^ self serveDelete ].
	^ self servePost
]

{ #category : #serving }
McpHttpExchange >> servePost [
	"Check the message and its headers, hand it to the endpoint and write its reply."
	| text message method problem kind |
	text := [ request body utf8Decoded ] on: Error do: [ :error | error return: nil ].
	text isNil ifTrue: [ ^ self refuse: 400 code: -32700 message: 'Parse error: the body is not UTF-8 text' id: nil ].
	message := [ McpEndpoint messageIn: text ] on: Error do: [ :error | error return: #unreadable ].
	message == #unreadable ifTrue: [ ^ self refuse: 400 code: -32700 message: 'Parse error: the body is not JSON' id: nil ].
	(message isKindOf: Dictionary) ifFalse: [ ^ self refuse: 400 code: -32600 message: 'Invalid Request: one JSON-RPC request or notification per POST (no batches)' id: nil ].
	method := message at: 'method' ifAbsent: [ nil ].
	requestId := McpEndpoint idIn: message.
	(self isLegacyResponse: message) ifTrue: [ ^ self serveResponse: text ].
	(method isKindOf: String) ifFalse: [ ^ self refuse: 400 code: -32600 message: 'Invalid Request: a POST carries a JSON-RPC request or notification, or in a legacy session the response to the server''s request' id: requestId ].
	modern := self isModern: message.
	problem := modern
		ifTrue: [ (message includesKey: 'id') ifTrue: [ self headerProblemOf: message method: method ] ifFalse: [ nil ] ]
		ifFalse: [ self legacyProblemOf: method ].
	(problem notNil and: [ modern ]) ifTrue: [ ^ self refuse: 400 code: self class headerMismatchCode message: 'Header mismatch: ', problem id: requestId ].
	problem isNil ifFalse: [ ^ self refuse: 400 code: -32600 message: problem id: requestId ].
	kind := (message includesKey: 'id')
		ifTrue: [ (modern not and: [ method = 'initialize' ]) ifTrue: [ #initialize ] ifFalse: [ #request ] ]
		ifFalse: [ #notification ].
	session := (modern or: [ kind == #initialize ]) ifTrue: [ nil ] ifFalse: [ request headerAt: 'mcp-session-id' ].
	self hand: kind text: text.
	self await
]

{ #category : #serving }
McpHttpExchange >> serveResponse: aText [
	"A legacy client's response to the endpoint's elicitation/create (2025-11-25, 2025-06-18; slice WS-MV3, ADR-035 K.4 item 6): in its session — Mcp-Session-Id, else 400 —, handed on as a notification is, answered 202 (2025-11-25's Sending Messages to the Server: a response is accepted with 202)."
	(self legacyProblemOf: nil) ifNotNil: [ :problem | ^ self refuse: 400 code: -32600 message: problem id: nil ].
	modern := false.
	session := request headerAt: 'mcp-session-id'.
	self hand: #notification text: aText.
	self await
]

{ #category : #checking }
McpHttpExchange >> isLegacyResponse: aMessage [
	"Whether aMessage is a JSON-RPC response — an id, a result or an error, no method — of the legacy era: neither its body nor its MCP-Protocol-Version names a modern revision (2026-07-28 has no request of the server's to answer)."
	(aMessage includesKey: 'method') ifTrue: [ ^ false ].
	(aMessage includesKey: 'id') ifFalse: [ ^ false ].
	((aMessage includesKey: 'result') or: [ aMessage includesKey: 'error' ]) ifFalse: [ ^ false ].
	^ (McpEndpoint modernVersions includes: (request headerAt: 'mcp-protocol-version')) not
]

{ #category : #serving }
McpHttpExchange >> serveDelete [
	"The end of a legacy session (C.5): its id, else 400; the endpoint answers whether it held it (200) or not (404)."
	session := request headerAt: 'mcp-session-id'.
	session isNil ifTrue: [ ^ self refuse: 400 code: -32600 message: 'Invalid Request: DELETE names the legacy session to end in Mcp-Session-Id' id: nil ].
	self hand: #delete text: nil.
	self await
]

{ #category : #checking }
McpHttpExchange >> isModern: aMessage [
	"Whether aMessage speaks the modern revision: its params._meta names a protocol version, or its MCP-Protocol-Version header a modern revision."
	^ (self bodyVersionOf: aMessage) notNil or: [ McpEndpoint modernVersions includes: (request headerAt: 'mcp-protocol-version') ]
]

{ #category : #checking }
McpHttpExchange >> bodyVersionOf: aMessage [
	"The io.modelcontextprotocol/protocolVersion of aMessage's params._meta, or nil."
	| params meta |
	params := aMessage at: 'params' ifAbsent: [ nil ].
	(params isKindOf: Dictionary) ifFalse: [ ^ nil ].
	meta := params at: '_meta' ifAbsent: [ nil ].
	(meta isKindOf: Dictionary) ifFalse: [ ^ nil ].
	^ meta at: 'io.modelcontextprotocol/protocolVersion' ifAbsent: [ nil ]
]

{ #category : #checking }
McpHttpExchange >> headerProblemOf: aMessage method: aMethod [
	"What is wrong with a modern request's protocol headers against its body, or nil (2026-07-28's Request Metadata and Server Validation)."
	| version params expected raw named |
	version := self bodyVersionOf: aMessage.
	(self problemOfHeader: 'MCP-Protocol-Version' expected: version) ifNotNil: [ :problem | ^ problem ].
	(self problemOfHeader: 'Mcp-Method' expected: aMethod) ifNotNil: [ :problem | ^ problem ].
	(self class namedMethods includes: aMethod) ifFalse: [ ^ nil ].
	params := aMessage at: 'params' ifAbsent: [ nil ].
	(params isKindOf: Dictionary) ifFalse: [ ^ 'the body has no params to name' ].
	expected := (aMethod beginsWith: 'tasks/')
		ifTrue: [ params at: 'taskId' ifAbsent: [ nil ] ]
		ifFalse: [
			(aMethod = 'tools/call' or: [ aMethod = 'prompts/get' ])
				ifTrue: [ params at: 'name' ifAbsent: [ nil ] ]
				ifFalse: [ params at: 'uri' ifAbsent: [ nil ] ] ].
	raw := request headerAt: 'mcp-name'.
	(self problemOfValue: raw header: 'Mcp-Name' expected: raw) ifNotNil: [ :problem | ^ problem ].
	named := self decodedName: raw.
	named == #invalid ifTrue: [ ^ 'the Mcp-Name header is not valid Base64 UTF-8 text' ].
	named = expected ifFalse: [ ^ 'the Mcp-Name header does not match the body' ].
	^ nil
]

{ #category : #checking }
McpHttpExchange >> problemOfHeader: aName expected: aValue [
	"Whether the header aName is present, in visible ASCII and equal to aValue."
	^ self problemOfValue: (request headerAt: aName) header: aName expected: aValue
]

{ #category : #checking }
McpHttpExchange >> problemOfValue: aHeaderValueOrNil header: aName expected: aValue [
	aHeaderValueOrNil isNil ifTrue: [ ^ 'the ', aName, ' header is missing' ].
	(aHeaderValueOrNil allSatisfy: [ :each | each asInteger = 9 or: [ each asInteger between: 32 and: 126 ] ]) ifFalse: [
		^ 'the ', aName, ' header holds a character that is not visible ASCII (a name beyond it is sent as =?base64?…?=)' ].
	aHeaderValueOrNil = aValue ifFalse: [ ^ 'the ', aName, ' header does not match the body' ].
	^ nil
]

{ #category : #checking }
McpHttpExchange >> decodedName: aHeaderValueOrNil [
	"The Mcp-Name header's value, decoded when it is in the Base64 sentinel form =?base64?…?= (2026-07-28's Value Encoding); #invalid for a sentinel that does not decode."
	| inner |
	aHeaderValueOrNil isNil ifTrue: [ ^ nil ].
	(aHeaderValueOrNil size >= 11 and: [ (WebText does: aHeaderValueOrNil startWith: '=?base64?') and: [ (aHeaderValueOrNil copyFrom: aHeaderValueOrNil size - 1 to: aHeaderValueOrNil size) = '?=' ] ]) ifFalse: [ ^ aHeaderValueOrNil ].
	inner := aHeaderValueOrNil copyFrom: 10 to: aHeaderValueOrNil size - 2.
	^ [ (Base64 decode: inner) utf8Decoded ] on: Error do: [ :error | error return: #invalid ]
]

{ #category : #checking }
McpHttpExchange >> legacyProblemOf: aMethod [
	"What keeps a legacy message from its session, or nil: a revision the header names that is not served, or a message after the handshake without its session's id."
	| version |
	version := request headerAt: 'mcp-protocol-version'.
	(version notNil and: [ (McpEndpoint supportedVersions includes: version) not ]) ifTrue: [
		^ 'Invalid Request: MCP-Protocol-Version ', version, ' is not served; the revisions served are ', (McpEndpoint supportedVersions inject: '' into: [ :all :each | all isEmpty ifTrue: [ each ] ifFalse: [ all, ', ', each ] ]) ].
	aMethod = 'initialize' ifTrue: [ ^ nil ].
	(request headerAt: 'mcp-session-id') isNil ifTrue: [
		^ 'Invalid Request: a legacy request after initialize names its session in Mcp-Session-Id, and a modern request carries _meta io.modelcontextprotocol/protocolVersion' ].
	^ nil
]

{ #category : #handing }
McpHttpExchange >> hand: aKind text: aTextOrNil [
	"Put the exchange on the endpoint's inbox, with a fresh reply queue of mine and an id of 16 hex digits of operating-system entropy."
	reply := SharedQueue new: self class replyCapacity producers: #one consumers: #one.
	exchange := Hex encode: (SystemEntropy bytes: 8).
	(SharedQueue on: route inbox) nextPut: (McpHttpItem
		kind: aKind
		exchange: exchange
		text: aTextOrNil
		session: session
		reply: reply reference
		modern: modern)
]

{ #category : #waiting }
McpHttpExchange >> await [
	"Take the reply's items as they come, polling the socket between them for the client's end, until the exchange is finished (or the longest wait passed)."
	| deadline |
	deadline := SystemClock monotonicMillis + self class longestWaitMillis.
	[ finished ] whileFalse: [
		[ finished not and: [ reply notEmpty ] ] whileTrue: [ self take: reply next ].
		finished ifFalse: [
			(socket hasClosedWithin: HttpServer pollTimeoutMillis) ifTrue: [ ^ self peerClosed ].
			SystemClock monotonicMillis > deadline ifTrue: [ ^ self peerClosed ] ] ]
]

{ #category : #waiting }
McpHttpExchange >> peerClosed [
	"The client went away before the reply: under the modern revision the request's cancellation (C.5), under the legacy one no cancellation — the call goes on and its reply is dropped."
	finished := true.
	(SharedQueue on: route inbox) nextPut: (McpHttpItem kind: (modern ifTrue: [ #cancel ] ifFalse: [ #gone ]) exchange: exchange)
]

{ #category : #waiting }
McpHttpExchange >> take: anItem [
	"One item of the reply queue."
	| kind |
	kind := anItem kind.
	kind == #session ifTrue: [ ^ minted := anItem text ].
	kind == #event ifTrue: [ ^ self event: anItem text ].
	kind == #response ifTrue: [ ^ self response: anItem text ].
	finished := true.
	kind == #accepted ifTrue: [ ^ self respond: (HttpResponse status: 202 reason: 'Accepted') ].
	kind == #deleted ifTrue: [ ^ self respond: (HttpResponse status: 200 reason: 'OK') ].
	kind == #unknownSession ifTrue: [ ^ self respond: (self errorResponse: 404 reason: 'Not Found' code: -32001 message: 'Session not found: open a new one with initialize' id: nil) ].
	"A stream begun ends without its response: the client cancelled, the server stopped or the endpoint failed."
	streaming ifTrue: [ ^ self endStream ].
	kind == #stopped ifTrue: [ ^ self respond: (self errorResponse: 503 reason: 'Service Unavailable' code: -32603 message: 'Internal error: the server stopped before the request was answered' id: requestId) ].
	kind == #failed ifTrue: [ ^ self respond: (self errorResponse: 500 reason: 'Internal Server Error' code: -32603 message: 'Internal error: the endpoint failed on the message' id: requestId) ].
	"#ended: the endpoint gave the exchange up for its client's cancel."
	self respond: (HttpResponse status: 202 reason: 'Accepted')
]

{ #category : #writing }
McpHttpExchange >> event: aText [
	"A notification of the request — its progress — before the response: the stream begins with the first, when the client takes one; otherwise it is dropped (the response alone follows)."
	streams ifFalse: [ ^ self ].
	streaming ifFalse: [
		(self write: (HttpResponse eventStreamHeadFor: self sessionHeaders)) ifFalse: [ ^ self ].
		streaming := true ].
	self writeEvent: aText
]

{ #category : #writing }
McpHttpExchange >> response: aText [
	"The response that ends the exchange: the last event of a stream, or a JSON object with its status."
	| status response |
	finished := true.
	streaming ifTrue: [
		self writeEvent: aText.
		^ self endStream ].
	status := self statusOf: aText.
	response := HttpResponse status: status reason: (self reasonOf: status) body: aText utf8Encoded contentType: 'application/json'.
	self sessionHeaders do: [ :pair | response headerAt: (pair at: 1) put: (pair at: 2) ].
	self respond: response
]

{ #category : #writing }
McpHttpExchange >> reasonOf: aStatus [
	aStatus = 200 ifTrue: [ ^ 'OK' ].
	aStatus = 404 ifTrue: [ ^ 'Not Found' ].
	^ 'Bad Request'
]

{ #category : #writing }
McpHttpExchange >> statusOf: aText [
	"The status of a JSON response (2026-07-28): a modern error -32601 is 404, HeaderMismatch and UnsupportedProtocolVersionError 400; every other response, and every legacy one, 200. Only a short text is read: an error response is a few hundred characters, a result can be 200 000."
	| message error code |
	modern ifFalse: [ ^ 200 ].
	aText size > 8192 ifTrue: [ ^ 200 ].
	message := [ Json parse: aText ] on: Error do: [ :failure | failure return: nil ].
	(message isKindOf: Dictionary) ifFalse: [ ^ 200 ].
	error := message at: 'error' ifAbsent: [ nil ].
	(error isKindOf: Dictionary) ifFalse: [ ^ 200 ].
	code := error at: 'code' ifAbsent: [ nil ].
	code = -32601 ifTrue: [ ^ 404 ].
	(code = self class headerMismatchCode or: [ code = -32022 ]) ifTrue: [ ^ 400 ].
	^ 200
]

{ #category : #writing }
McpHttpExchange >> sessionHeaders [
	"The Mcp-Session-Id an initialize opened, to be named on the response that answers it."
	^ minted isNil ifTrue: [ #() ] ifFalse: [ { { 'Mcp-Session-Id'. minted } } ]
]

{ #category : #writing }
McpHttpExchange >> writeEvent: aText [
	"One Server-Sent Event, the message on one data line (Json renders no line end)."
	| writer |
	writer := ByteWriter new.
	writer nextPutUtf8: 'event: message'; nextPut: 10.
	writer nextPutUtf8: 'data: '; nextPutUtf8: aText; nextPut: 10; nextPut: 10.
	self write: writer contents
]

{ #category : #writing }
McpHttpExchange >> endStream [
	finished := true.
	[ socket shutdown ] on: NetError do: [ :error | error return: nil ]
]

{ #category : #writing }
McpHttpExchange >> write: aByteArray [
	"Write on the socket; a client gone meanwhile ends the exchange as its leaving does (peerClosed). Answers whether it was written."
	^ [ socket write: aByteArray. true ] on: NetError do: [ :error |
		finished ifFalse: [ self peerClosed ].
		error return: false ]
]

{ #category : #writing }
McpHttpExchange >> respond: anHttpResponse [
	finished := true.
	(self write: anHttpResponse asBytes) ifTrue: [ self endStream ]
]

{ #category : #writing }
McpHttpExchange >> refuse: aStatus code: aCode message: aString id: anIdOrNil [
	"A refusal before anything is handed on: aStatus with a JSON-RPC error."
	self respond: (self errorResponse: aStatus reason: (self reasonOf: aStatus) code: aCode message: aString id: anIdOrNil)
]

{ #category : #writing }
McpHttpExchange >> errorResponse: aStatus reason: aReason code: aCode message: aString id: anIdOrNil [
	| error |
	error := Dictionary new
		at: 'jsonrpc' put: '2.0';
		at: 'id' put: anIdOrNil;
		at: 'error' put: (Dictionary new at: 'code' put: aCode; at: 'message' put: aString; yourself);
		yourself.
	^ HttpResponse status: aStatus reason: aReason body: (Json render: error) utf8Encoded contentType: 'application/json'
]
