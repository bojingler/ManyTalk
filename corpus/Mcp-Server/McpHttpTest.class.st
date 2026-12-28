"The HTTP carrier of the MCP endpoint without a network (ADR-035 C.2, C.5; slice WS-MC3): McpHttpExchange's refusals before anything is handed on, over a MemorySocket — a body that is no JSON or a batch (400, -32700 and -32600), a modern request whose protocol headers do not match its body (400, HeaderMismatch -32020), a legacy request without its session's id (400) —, the Mcp-Name header's Base64 sentinel form decoded, and McpHttp's handling of its inbox over a real endpoint and reply queues of the test's: an initialize's session id before its response, a later legacy message under its session, one naming a session the endpoint does not hold (#unknownSession), a notification #accepted, a modern request answered under its exchange, DELETE ending a session, a call its legacy client cancelled ended (#ended), and the end of serving; and how an exchange answers one that ends without a reply (202 for a cancelled call, 503 at the end of serving, 500 for an endpoint's failure, a stream begun just ended). Since slice WS-MV3: a legacy session's answer to the endpoint's elicitation/create, POSTed as a response, resuming the call on its own exchange. The legs over real sockets, the event stream and the modern cancel among them, are crates/manytalk/tests/serve.rs's."
Class {
	#name : #McpHttpTest,
	#superclass : #TestCase,
	#instVars : [ 'carrier', 'recorder' ],
	#category : 'Mcp-Server'
}

{ #category : #running }
McpHttpTest >> setUp [
	recorder := ChangeJournal recorder.
	carrier := McpHttp inbox: (SharedQueue new: 8 producers: #many consumers: #one) profile: #all.
	carrier startEndpoint
]

{ #category : #running }
McpHttpTest >> tearDown [
	carrier endpoint stop.
	ChangeJournal install: recorder
]

{ #category : #support }
McpHttpTest >> crlf [
	^ #[13 10] utf8Decoded
]

{ #category : #support }
McpHttpTest >> post: aBody headers: someLines [
	"The bytes McpHttpExchange writes for a POST of aBody with the header lines someLines, its token already checked; only a refusal returns before the inbox."
	| head request socket |
	head := StringBuilder new.
	head nextPutAll: 'POST /mcp HTTP/1.1'; nextPutAll: self crlf; nextPutAll: 'Host: 127.0.0.1:8799'.
	someLines do: [ :each | head nextPutAll: self crlf; nextPutAll: each ].
	request := HttpRequest parseHead: head contents utf8Encoded.
	request body: aBody utf8Encoded.
	socket := MemorySocket on: #[].
	McpHttpExchange serve: request on: socket route: (HttpMcpRoute token: 'unused' inbox: nil exchangeClass: McpHttpExchange) port: 8799.
	^ socket written utf8Decoded
]

{ #category : #support }
McpHttpTest >> modernCall [
	^ '{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"image_info","arguments":{},"_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientCapabilities":{}}}}'
]

{ #category : #support }
McpHttpTest >> item: aKind exchange: anId text: aText session: aSession reply: aQueue modern: aBoolean [
	^ McpHttpItem kind: aKind exchange: anId text: aText session: aSession reply: aQueue reference modern: aBoolean
]

{ #category : #support }
McpHttpTest >> initializeText [
	^ '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"McpHttpTest","version":"1"}}}'
]

{ #category : #support }
McpHttpTest >> openSession [
	"An initialize through the carrier; answers the session id its reply queue names first."
	| queue session response |
	queue := SharedQueue new: 8.
	carrier take: (self item: #initialize exchange: 'e-init' text: self initializeText session: nil reply: queue modern: false).
	session := queue next.
	self assert: session kind equals: #session.
	self assert: session text size equals: 32.
	response := queue next.
	self assert: response kind equals: #response.
	self assert: ((Json parse: response text) at: 'result') ~= nil.
	self assert: queue isEmpty.
	^ session text
]

{ #category : #tests }
McpHttpTest >> testARefusalComesBeforeAnythingIsHandedOn [
	"A body that is no JSON, a batch, a response, a legacy request without its session's id and an unsupported legacy revision are 400 with a JSON-RPC error; the route's inbox, nil here, is never touched."
	| var written |
	written := self post: 'not json' headers: #().
	self assert: (WebText does: written startWith: 'HTTP/1.1 400').
	self assert: (written includesSubstring: '-32700').
	written := self post: '[]' headers: #().
	self assert: (WebText does: written startWith: 'HTTP/1.1 400').
	self assert: (written includesSubstring: '-32600').
	written := self post: '{"jsonrpc":"2.0","id":1,"result":{}}' headers: #().
	self assert: (written includesSubstring: '-32600').
	written := self post: '{"jsonrpc":"2.0","id":1,"method":"tools/list","params":{}}' headers: #().
	self assert: (WebText does: written startWith: 'HTTP/1.1 400').
	self assert: (written includesSubstring: 'Mcp-Session-Id').
	written := self post: self initializeText headers: #('MCP-Protocol-Version: 2024-11-05').
	self assert: (WebText does: written startWith: 'HTTP/1.1 400')
]

{ #category : #tests }
McpHttpTest >> testAModernRequestsHeadersMustMatchItsBody [
	"2026-07-28's Server Validation: MCP-Protocol-Version, Mcp-Method and, for tools/call, Mcp-Name are present, visible ASCII and equal to the body's values, else 400 with HeaderMismatch (-32020) and the request's id."
	| written |
	#( #('Mcp-Method: tools/call' 'Mcp-Name: image_info')
	   #('MCP-Protocol-Version: 2026-07-28' 'Mcp-Name: image_info')
	   #('MCP-Protocol-Version: 2026-07-28' 'Mcp-Method: tools/call')
	   #('MCP-Protocol-Version: 2025-11-25' 'Mcp-Method: tools/call' 'Mcp-Name: image_info')
	   #('MCP-Protocol-Version: 2026-07-28' 'Mcp-Method: tools/list' 'Mcp-Name: image_info')
	   #('MCP-Protocol-Version: 2026-07-28' 'Mcp-Method: tools/call' 'Mcp-Name: evaluate')
	   #('MCP-Protocol-Version: 2026-07-28' 'Mcp-Method: tools/call' 'Mcp-Name: =?base64?bm90IHRoaXM=?=')
	   #('MCP-Protocol-Version: 2026-07-28' 'Mcp-Method: tools/call' 'Mcp-Name: =?base64?!!!!?=') ) do: [ :lines | | refused |
		refused := self post: self modernCall headers: lines.
		self assert: (WebText does: refused startWith: 'HTTP/1.1 400').
		self assert: (refused includesSubstring: '"code":-32020').
		self assert: (refused includesSubstring: '"id":3') ].
	"A request whose header names a modern revision but whose body carries none is a mismatch too."
	written := self post: '{"jsonrpc":"2.0","id":4,"method":"tools/list","params":{}}' headers: #('MCP-Protocol-Version: 2026-07-28' 'Mcp-Method: tools/list').
	self assert: (written includesSubstring: '"code":-32020')
]

{ #category : #tests }
McpHttpTest >> testARefusalCarriesAnIdOnlyWhereItCanNameARequest [
	"As the endpoint has it (McpEndpoint class >> idIn:): a string or an integer of at most 64 bits, else null."
	#('4' '"4"' '1.5' '9223372036854775808' 'true') with: #('4' '"4"' 'null' 'null' 'null') do: [ :id :answered |
		{ { ',"method":"tools/list"'. #('MCP-Protocol-Version: 2026-07-28' 'Mcp-Method: tools/list') }.
			{ ',"method":"tools/list"'. #() }.
			{ ',"method":7'. #() } } do: [ :pair | | written |
				written := self post: '{"jsonrpc":"2.0","id":', id, (pair at: 1), ',"params":{}}' headers: (pair at: 2).
				self assert: (written beginsWith: 'HTTP/1.1 400').
				self assert: (written includesSubstring: '"id":', answered, '}') | (written includesSubstring: '"id":', answered, ',') ] ]
]

{ #category : #tests }
McpHttpTest >> testTheNameHeaderDecodesItsBase64Form [
	| exchange |
	exchange := McpHttpExchange basicNew.
	self assert: (exchange decodedName: 'image_info') equals: 'image_info'.
	self assert: (exchange decodedName: '=?base64?aW1hZ2VfaW5mbw==?=') equals: 'image_info'.
	self assert: (exchange decodedName: '=?base64?SGVsbG8sIOS4lueVjA==?=') equals: #[72 101 108 108 111 44 32 228 184 150 231 149 140] utf8Decoded.
	self assert: (exchange decodedName: '=?base64?!?=') equals: #invalid.
	self assert: (exchange decodedName: nil) isNil
]

{ #category : #tests }
McpHttpTest >> testTheCarrierScopesTheLegacySessionsAndTheModernExchanges [
	"An initialize's session id comes before its response; a later legacy message is served under its session, a notification answered #accepted; a session the endpoint does not hold is #unknownSession; a modern request is answered under its exchange; DELETE ends a session (#deleted), after which it is unknown."
	| session queue var reply |
	session := self openSession.
	self assert: (carrier endpoint hasLegacySession: session).
	queue := SharedQueue new: 8.
	carrier take: (self item: #notification exchange: 'e-n' text: '{"jsonrpc":"2.0","method":"notifications/initialized"}' session: session reply: queue modern: false).
	self assert: queue next kind equals: #accepted.
	carrier take: (self item: #request exchange: 'e-1' text: '{"jsonrpc":"2.0","id":2,"method":"ping"}' session: session reply: queue modern: false).
	reply := queue next.
	self assert: reply kind equals: #response.
	self assert: ((Json parse: reply text) at: 'id') equals: 2.
	carrier take: (self item: #request exchange: 'e-2' text: '{"jsonrpc":"2.0","id":2,"method":"ping"}' session: 'ffffffffffffffffffffffffffffffff' reply: queue modern: false).
	self assert: queue next kind equals: #unknownSession.
	carrier take: (self item: #request exchange: 'e-3' text: self modernCall session: nil reply: queue modern: true).
	reply := queue next.
	self assert: reply kind equals: #response.
	self assert: (((Json parse: reply text) at: 'result') at: 'resultType') equals: 'complete'.
	carrier take: (self item: #delete exchange: 'e-4' text: nil session: session reply: queue modern: false).
	self assert: queue next kind equals: #deleted.
	self deny: (carrier endpoint hasLegacySession: session).
	carrier take: (self item: #delete exchange: 'e-5' text: nil session: session reply: queue modern: false).
	self assert: queue next kind equals: #unknownSession.
	self assert: queue isEmpty.
	self deny: (carrier take: McpHttpExchange endOfServing)
]

{ #category : #tests }
McpHttpTest >> testALegacyCancelEndsItsExchangeWithoutAWord [
	"A call queued behind another in its workspace, cancelled by its legacy client's notifications/cancelled, gets no JSON-RPC reply: its exchange's reply queue gets #ended, so that the connection task waiting for it answers 202 and ends; the cancel itself is #accepted."
	| session queue opened workspace first second cancel item |
	session := self openSession.
	queue := SharedQueue new: 8.
	carrier take: (self item: #request exchange: 'e-open' text: '{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"open_workspace","arguments":{}}}' session: session reply: queue modern: false).
	opened := Json parse: queue next text.
	workspace := ((opened at: 'result') at: 'structuredContent') at: 'workspace'.
	first := SharedQueue new: 8.
	second := SharedQueue new: 8.
	carrier take: (self item: #request exchange: 'e-a' text: '{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"evaluate","arguments":{"workspace":"', workspace, '","source":"SystemClock sleepMillis: 200. 1"}}}' session: session reply: first modern: false).
	carrier take: (self item: #request exchange: 'e-b' text: '{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"evaluate","arguments":{"workspace":"', workspace, '","source":"2"}}}' session: session reply: second modern: false).
	cancel := SharedQueue new: 8.
	carrier take: (self item: #notification exchange: 'e-c' text: '{"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":4}}' session: session reply: cancel modern: false).
	self assert: cancel next kind equals: #accepted.
	self assert: second next kind equals: #ended.
	[ first isEmpty ] whileTrue: [ carrier endpoint serveSlice. SystemClock sleepMillis: 10 ].
	item := first next.
	self assert: item kind equals: #response.
	self assert: (item text includesSubstring: '"printString":"1"')
]

{ #category : #tests }
McpHttpTest >> testAnExchangeEndedWithoutAReplyIsAnswered [
	"The review of slice WS-MC3, m5: an exchange that ends without its response still gets an HTTP answer — 202 and no body for a call its client cancelled (#ended), 503 at the end of serving (#stopped) and 500 for an endpoint that failed on the message (#failed), each of the last two with JSON-RPC's internal error (-32603)."
	#( #(#ended 'HTTP/1.1 202 Accepted' nil) #(#stopped 'HTTP/1.1 503' '-32603') #(#failed 'HTTP/1.1 500' '-32603') ) do: [ :case | | socket exchange written |
		socket := MemorySocket on: #[].
		exchange := McpHttpExchange basicNew
			setRequest: (HttpRequest parseHead: ('POST /mcp HTTP/1.1', self crlf, 'Host: 127.0.0.1:8799') utf8Encoded)
			socket: socket
			route: (HttpMcpRoute token: 'unused' inbox: nil exchangeClass: McpHttpExchange)
			port: 8799.
		exchange take: (McpHttpItem kind: (case at: 1)).
		written := socket written utf8Decoded.
		self assert: (WebText does: written startWith: (case at: 2)).
		(case at: 3) isNil
			ifTrue: [ self assert: (written includesSubstring: 'Content-Length: 0') ]
			ifFalse: [ self assert: (written includesSubstring: (case at: 3)) ] ]
]

{ #category : #tests }
McpHttpTest >> testALegacySessionAnswersTheEndpointsElicitationByAPost [
	"Slice WS-MV3 (ADR-035 K.4 item 6): in a legacy session that declared elicitation, a save over another workspace's version stays in flight while the endpoint's elicitation/create goes out on the call's exchange as an event, before any response; the client's response, POSTed in the session — a notification to the carrier —, is #accepted and resumes the call, whose response follows on its own exchange."
	| session a b |
	session := self openSessionWith: '{"elicitation":{}}'.
	a := self workspaceIn: session id: 2.
	b := self workspaceIn: session id: 3.
	(McpEndpointFixture includesSelector: #mcpHttpAsked) ifTrue: [ McpEndpointFixture removeSelector: #mcpHttpAsked ].
	[ | first read saving event request accepted response |
	first := self call: 'save_method' arguments: '{"workspace":"', a, '","class":"McpEndpointFixture","side":"instance","source":"mcpHttpAsked ^ 1","base":"absent"}' id: 4 in: session.
	self assert: (first includesSubstring: '"isError":false').
	read := Json parse: (self call: 'method_source' arguments: '{"workspace":"', b, '","class":"McpEndpointFixture","side":"instance","selector":"mcpHttpAsked"}' id: 5 in: session).
	saving := SharedQueue new: 8.
	carrier take: (self item: #request exchange: 'e-save' text: '{"jsonrpc":"2.0","id":6,"method":"tools/call","params":{"name":"save_method","arguments":{"workspace":"', b, '","class":"McpEndpointFixture","side":"instance","source":"mcpHttpAsked ^ 2","base":"', (((read at: 'result') at: 'structuredContent') at: 'base'), '"}}}' session: session reply: saving modern: false).
	event := saving next.
	self assert: #event equals: event kind.
	request := Json parse: event text.
	self assert: 'elicitation/create' equals: (request at: 'method').
	self assert: saving isEmpty.
	accepted := SharedQueue new: 8.
	carrier take: (self item: #notification exchange: 'e-answer' text: '{"jsonrpc":"2.0","id":"', (request at: 'id'), '","result":{"action":"accept","content":{"decision":"replace"}}}' session: session reply: accepted modern: false).
	self assert: #accepted equals: accepted next kind.
	response := saving next.
	self assert: #response equals: response kind.
	self assert: (response text includesSubstring: '"isError":false').
	self assert: 2 equals: McpEndpointFixture new mcpHttpAsked ]
		ensure: [ (McpEndpointFixture includesSelector: #mcpHttpAsked) ifTrue: [ McpEndpointFixture removeSelector: #mcpHttpAsked ] ]
]

{ #category : #support }
McpHttpTest >> openSessionWith: someCapabilities [
	"A legacy initialize through the carrier declaring someCapabilities (a JSON object's text); the session id."
	| queue session |
	queue := SharedQueue new: 8.
	carrier take: (self item: #initialize exchange: 'e-init' text: '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":', someCapabilities, ',"clientInfo":{"name":"McpHttpTest","version":"1"}}}' session: nil reply: queue modern: false).
	session := queue next.
	self assert: session kind equals: #session.
	queue next.
	^ session text
]

{ #category : #support }
McpHttpTest >> call: aTool arguments: someArguments id: anId in: aSession [
	"A legacy tools/call the endpoint answers at once (no workspace's session): its response's text."
	| queue item |
	queue := SharedQueue new: 8.
	carrier take: (self item: #request exchange: 'e-', anId printString text: '{"jsonrpc":"2.0","id":', anId printString, ',"method":"tools/call","params":{"name":"', aTool, '","arguments":', someArguments, '}}' session: aSession reply: queue modern: false).
	item := queue next.
	self assert: item kind equals: #response.
	^ item text
]

{ #category : #support }
McpHttpTest >> workspaceIn: aSession id: anId [
	"A workspace opened in the legacy session aSession: its handle."
	^ (((Json parse: (self call: 'open_workspace' arguments: '{}' id: anId in: aSession)) at: 'result') at: 'structuredContent') at: 'workspace'
]

{ #category : #tests }
McpHttpTest >> testTheCarriersLoopWaitsForAnExchangeAndTheEnd [
	"M0 (slice WS-K89; D189): the HTTP carrier's loop (serveRound) finds nothing to do and waits; a connection task's message, put 50 ms later on the many-producer inbox — its transaction's commit publishing it —, signals it, and the reply reaches the exchange's queue; the listener's #end, put while it waits, signals it too and ends serving. No wait ends at a deadline or the backstop."
	| inbox inboxReference http reply replyReference text |
	inbox := SharedQueue new: 8 producers: #many consumers: #one.
	inboxReference := inbox reference.
	http := McpHttp inbox: inbox profile: #all.
	inbox watchPuts.
	http startEndpoint.
	http endpoint backstopMillis: 3600000.
	http endpoint backstopEnds: true.
	reply := SharedQueue new: 8.
	replyReference := reply reference.
	text := self modernCall.
	[ | var going counts |
	Task execute: [
		SystemClock sleepMillis: 50.
		(SharedQueue on: inboxReference) nextPut: (McpHttpItem kind: #request exchange: 'e-wait' text: text session: nil reply: replyReference modern: true) ].
	[ reply isEmpty ] whileTrue: [ self assert: http serveRound ].
	self assert: #response equals: reply next kind.
	Task execute: [
		SystemClock sleepMillis: 50.
		(SharedQueue on: inboxReference) nextPut: (McpHttpItem kind: #end) ].
	going := true.
	1 to: 100 do: [ :round | going ifTrue: [ going := http serveRound ] ].
	self deny: going.
	counts := http endpoint wakeCounts.
	self assert: (counts at: 1) >= 2.
	self assert: #(0 0) asArray equals: (counts copyFrom: 2 to: 3).
	self assert: 0 equals: http endpoint missedWakes ]
		ensure: [
			inbox unwatchPuts.
			http endpoint stop ]
]
