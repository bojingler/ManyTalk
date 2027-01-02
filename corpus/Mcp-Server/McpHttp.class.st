"The MCP endpoint's carrier under manytalk serve --mcp (ADR-035 C.1, C.5, D.3, J.9; slice WS-MC3): Streamable HTTP at /mcp, beside the browser tools' page and /ws on the same listener and image. Each POST is a connection task, as every request is (McpHttpExchange); it puts its message on my inbox — a queue of many producers, the connection tasks and the listener, and one consumer, me — with the reference of a reply queue of its own, whose one producer I am, and waits for its reply there while it polls its socket. I hand each message to the endpoint (receive:exchange:session:, the exchange its id) and put every message the endpoint sends for an exchange on its reply queue, the response last (send:exchange:final:): so the endpoint stays transport-free, and its tools, workspaces, progress and cancellation are the stdio carrier's.

The host evaluates serveOn:assetsDir:sourcesDir:applicationPackages:pageToken:mcpToken:profile:host: first — under its supervisor (ADR-035 J.6, slice WS-RJ2) serveOn:listenerHandle:… with the listener the host bound, whose connections the supervisor's held port forwards —, in a fresh process: the sources writer over the granted sources root, the listener on 127.0.0.1 with the page's token and the route of /mcp (HttpMcpRoute: the MCP token, my inbox, McpHttpExchange) — both tokens made by the host and handed in, so that a supervisor can hold them across children (J.6, J.9) —, the image marked served, and me, answered as { the carrier. the listener's reference. the page's URL }. The host writes the token files and re-arms the same process with my serve, so that the endpoint and its workspaces are that process's.

The legacy era (C.2): an initialize opens a session under a key I mint (McpEndpoint >> mintLegacySession), whose id I put on the exchange's reply queue before its response, for the Mcp-Session-Id header; a later legacy message naming a session the endpoint does not hold is answered #unknownSession (404); DELETE ends a session. A modern message is scoped by its exchange. A client's closing of a modern response stream comes as #cancel: the endpoint cancels the exchange's call (cancelExchange:) and nothing more is sent for it; a legacy client's leaving as #gone, which cancels nothing. An exchange the endpoint gives up for its client's cancel is #ended (202), one waiting at the end of serving #stopped (503), one whose message the endpoint failed on #failed (500). Messages for an exchange whose connection task is gone, or whose reply queue is full, are dropped: I never wait on a connection task.

serve runs the endpoint until the listener's stop puts #end on the inbox — the stop line, the end of a watched standard input, Stop server… —, then stops it: every workspace closed with the server (C.5), every exchange still waiting ended. Process-owned."
Class {
	#name : #McpHttp,
	#superclass : #IdentityObject,
	#instVars : [ 'endpoint', 'inbox', 'exchanges', 'holding', 'holdingFor', 'sourcesWriter', 'listener', 'url', 'profile', 'host' ],
	#category : 'Mcp-Server'
}

{ #category : #constants }
McpHttp class >> inboxCapacity [
	"How many exchanges the endpoint's inbox holds before a connection task waits to put its own."
	^ 64
]

{ #category : #'instance creation' }
McpHttp class >> serveOn: aPort assetsDir: anAssetsDirOrNil sourcesDir: aSourcesPathOrNil applicationPackages: someNamesOrNil pageToken: aPageTokenText mcpToken: aMcpTokenText profile: aProfile host: somePairs [
	"The setup of manytalk serve --mcp, in the process that then serves the endpoint (ADR-035 C.5): with aSourcesPathOrNil the sources writer, confined to someNamesOrNil (B.4, B.5); the listener on 127.0.0.1 at aPort (0 picks a free port), bound here — a port that cannot be bound signals NetError —, serving the browser tools with aPageTokenText and /mcp with aMcpTokenText, each a token of its own (D.3); the image marked served (E.3); and the carrier, its endpoint's profile aProfile (#all or #read, D.5) and somePairs the host's words for image_info. Answers { the carrier. the listener's reference. the page's URL }."
	^ self serveOn: aPort listenerHandle: nil assetsDir: anAssetsDirOrNil sourcesDir: aSourcesPathOrNil applicationPackages: someNamesOrNil pageToken: aPageTokenText mcpToken: aMcpTokenText profile: aProfile host: somePairs
]

{ #category : #'instance creation' }
McpHttp class >> serveOn: aPort listenerHandle: aHandleOrNil assetsDir: anAssetsDirOrNil sourcesDir: aSourcesPathOrNil applicationPackages: someNamesOrNil pageToken: aPageTokenText mcpToken: aMcpTokenText profile: aProfile host: somePairs [
	"As serveOn:assetsDir:sourcesDir:applicationPackages:pageToken:mcpToken:profile:host:, and with aHandleOrNil the listener the host bound and handed over as its SmallInteger handle (ADR-035 J.6; slice WS-RJ2): a supervised child's private listener, which its supervisor's held port forwards to; nothing is bound here, and aPort — the supervisor's port — is what the URL and the Host and Origin rules name (HttpServer >> adoptListenerHandle:)."
	| queue var writer server reference carrier |
	queue := SharedQueue new: self inboxCapacity producers: #many consumers: #one.
	SystemChangeNotifier applicationPackages: someNamesOrNil.
	writer := nil.
	aSourcesPathOrNil isNil ifFalse: [ writer := SourcesWriter spawnOn: aSourcesPathOrNil applicationPackages: someNamesOrNil ].
	server := HttpServer on: aPort token: (SessionToken withText: aPageTokenText).
	server assetsDir: anAssetsDirOrNil.
	server sessionClass: ToolSession.
	server sourcesWriter: writer.
	server mcpRoute: (HttpMcpRoute token: aMcpTokenText inbox: queue reference exchangeClass: McpHttpExchange).
	aHandleOrNil isNil ifFalse: [ server adoptListenerHandle: aHandleOrNil ].
	server start.
	TestCase beServed.
	reference := server spawnListener.
	carrier := self basicNew setInbox: queue sourcesWriter: writer listener: reference url: server url profile: aProfile host: somePairs.
	^ { carrier. reference. server url }
]

{ #category : #'instance creation' }
McpHttp class >> inbox: aQueue profile: aProfile [
	"A carrier over aQueue with no listener and no sources writer, for the tests (McpHttpTest)."
	^ self basicNew setInbox: aQueue sourcesWriter: nil listener: nil url: nil profile: aProfile host: #()
]

{ #category : #initialization }
McpHttp >> setInbox: aQueue sourcesWriter: aWriterOrNil listener: aListener url: aUrl profile: aProfile host: somePairs [
	inbox := aQueue.
	sourcesWriter := aWriterOrNil.
	listener := aListener.
	url := aUrl.
	profile := aProfile.
	host := Dictionary new.
	somePairs do: [ :pair | host at: (pair at: 1) put: (pair at: 2) ].
	exchanges := Dictionary new
]

{ #category : #accessing }
McpHttp >> endpoint [
	^ endpoint
]

{ #category : #accessing }
McpHttp >> url [
	"The page's URL with its token, which the host prints once (ADR-008)."
	^ url
]

{ #category : #serving }
McpHttp >> serve [
	"Run the endpoint over my inbox until the end of serving, then stop it — every workspace closed, its evaluation cancelled — and end every exchange still waiting. Should I fail, the listener is stopped too, so that no request waits on an endpoint that is gone. The entry of manytalk serve --mcp's endpoint process."
	| var ended |
	ended := false.
	"Slice WS-K89: every put on my inbox — a connection task's message or cancel, the listener's end — signals my process, which waits without polling (serveRound)."
	inbox watchPuts.
	[ self startEndpoint.
	  [ self serveRound ] whileTrue.
	  ended := true ] ensure: [
		endpoint stop.
		inbox unwatchPuts.
		self endExchanges.
		ended ifFalse: [ [ listener send: #stop ] on: Error do: [ :error | error return: nil ] ] ].
	^ nil
]

{ #category : #serving }
McpHttp >> startEndpoint [
	"Make and start the endpoint over me: the host's words, the sources writer, the listener, the profile and HTTP's bound of a call (E.4: 240 s). Answers it."
	endpoint := McpEndpoint on: self.
	endpoint host: host; sourcesWriter: sourcesWriter; listener: listener; profile: profile; timeoutMaximum: McpEndpoint httpTimeoutMaximum.
	^ endpoint start
]

{ #category : #serving }
McpHttp >> serveRound [
	"One round: the inbox's items taken, a slice of the endpoint served, a wait for an event or the endpoint's next deadline when there was nothing to do (slice WS-K89: McpEndpoint >> awaitEventAfter:over:, my process's event count read before anything is looked at; until 0.8.1 a park of 20 ms). False at the end of serving. The browser page's answers to the endpoint's approvals queued before an item are taken before it (slice WS-MC5): the listener queues an answer before the tab is told it was taken, so the model's repeated call after the user answered finds the answer (McpEndpoint >> matchingApprovalOf:), where until 0.7.0 a call that came in the same round was asked again, approvalPending."
	| var any epoch |
	epoch := Processor eventCount.
	any := false.
	[ endpoint hasDeferred not and: [ inbox isEmpty ] ] whileFalse: [ | item |
		any := true.
		item := endpoint hasDeferred ifTrue: [ endpoint takeDeferred ] ifFalse: [ inbox next ].
		endpoint serveBrowserAnswers.
		(self take: item) ifFalse: [ ^ false ] ].
	(endpoint serveSlice or: [ any ]) ifTrue: [
		endpoint judgeBackstop.
		^ true ].
	endpoint judgeBackstop.
	endpoint awaitEventAfter: epoch over: inbox.
	^ true
]

{ #category : #serving }
McpHttp >> take: anItem [
	"One item of the inbox; false for the end of serving."
	| kind |
	kind := anItem kind.
	kind == #end ifTrue: [ ^ false ].
	kind == #cancel ifTrue: [
		exchanges removeKey: anItem exchange ifAbsent: [ nil ].
		endpoint cancelExchange: anItem exchange.
		^ true ].
	kind == #gone ifTrue: [
		exchanges removeKey: anItem exchange ifAbsent: [ nil ].
		^ true ].
	kind == #delete ifTrue: [
		self answerDelete: anItem.
		^ true ].
	self deliver: anItem.
	^ true
]

{ #category : #serving }
McpHttp >> takeBeside [
	"While the endpoint waits for a work (McpEndpoint >> takeBeside): my inbox's items taken, each served now or put aside. Answers whether there was one."
	| var any |
	any := false.
	[ inbox isEmpty ] whileFalse: [ | item kind var key |
		item := inbox next.
		any := true.
		key := nil.
		kind := item kind.
		(kind == #cancel or: [ kind == #gone or: [ kind == #delete ] ])
			ifTrue: [ self take: item ]
			ifFalse: [
				kind == #end ifFalse: [ key := item isModern ifTrue: [ item exchange ] ifFalse: [ item session ] ].
				(kind ~~ #end and: [ endpoint isTextServedBeside: item text ])
					ifTrue: [ (endpoint holdsPing: item text item: item) ifFalse: [ self deliver: item ] ]
					ifFalse: [ endpoint defer: item text: (kind == #end ifTrue: [ '{}' ] ifFalse: [ item text ]) exchange: item exchange session: key ] ] ].
	^ any
]

{ #category : #serving }
McpHttp >> answerDelete: anItem [
	"DELETE of a legacy session: ended when the endpoint holds it (#deleted), else #unknownSession."
	| queue |
	queue := SharedQueue on: anItem reply.
	(endpoint hasLegacySession: anItem session)
		ifTrue: [
			endpoint endLegacySession: anItem session.
			self put: (McpHttpItem kind: #deleted) on: queue ]
		ifFalse: [ self put: (McpHttpItem kind: #unknownSession) on: queue ]
]

{ #category : #serving }
McpHttp >> deliver: anItem [
	"A message (#request, #initialize, #notification): handed to the endpoint under its scope — an initialize under a session key minted now, a legacy message under its session (#unknownSession when the endpoint holds none), a modern one under its exchange —, what the endpoint sends meanwhile held, so that an initialize's session id goes before its response, and a notification answered #accepted."
	| queue key failed var held |
	queue := SharedQueue on: anItem reply.
	key := anItem isModern
		ifTrue: [ anItem exchange ]
		ifFalse: [ anItem kind == #initialize ifTrue: [ endpoint mintLegacySession ] ifFalse: [ anItem session ] ].
	(anItem isModern not and: [ anItem kind ~~ #initialize and: [ (endpoint hasLegacySession: key) not ] ]) ifTrue: [
		^ self put: (McpHttpItem kind: #unknownSession) on: queue ].
	anItem kind == #notification ifFalse: [ exchanges at: anItem exchange put: queue ].
	"A request's messages go at once: it may take long, and report its progress. The opening of a session and a notification never do."
	anItem kind == #request ifFalse: [
		holding := OrderedCollection new.
		holdingFor := anItem exchange ].
	failed := [ endpoint receive: anItem text exchange: anItem exchange session: key. false ] on: Error do: [ :error | error return: true ].
	held := #().
	anItem kind == #request ifFalse: [
		held := holding.
		holding := nil.
		holdingFor := nil ].
	failed ifTrue: [
		"A failure of the endpoint itself ends this exchange alone, as a connection's failure ends its task alone."
		(anItem kind == #request and: [ (exchanges includesKey: anItem exchange) not ]) ifTrue: [ ^ self ].
		exchanges removeKey: anItem exchange ifAbsent: [ nil ].
		^ self put: (McpHttpItem kind: #failed) on: queue ].
	(anItem kind == #initialize and: [ endpoint hasLegacySession: key ]) ifTrue: [ self put: (McpHttpItem kind: #session text: key) on: queue ].
	held do: [ :each | self put: each on: queue ].
	anItem kind == #notification ifTrue: [ self put: (McpHttpItem kind: #accepted) on: queue ]
]

{ #category : #carrying }
McpHttp >> send: aText exchange: anExchangeOrNil final: aBoolean [
	"One message of the endpoint for an exchange: put on its reply queue — held while the endpoint receives that exchange's own message — as an #event, or the #response that ends the exchange. A message for an exchange gone or unknown is dropped."
	| queue item |
	anExchangeOrNil isNil ifTrue: [ ^ self ].
	item := McpHttpItem kind: (aBoolean ifTrue: [ #response ] ifFalse: [ #event ]) text: aText.
	(holding notNil and: [ holdingFor = anExchangeOrNil ]) ifTrue: [
		holding add: item.
		aBoolean ifTrue: [ exchanges removeKey: anExchangeOrNil ifAbsent: [ nil ] ].
		^ self ].
	queue := exchanges at: anExchangeOrNil ifAbsent: [ ^ self ].
	aBoolean ifTrue: [ exchanges removeKey: anExchangeOrNil ].
	self put: item on: queue
]

{ #category : #carrying }
McpHttp >> abandon: anExchange [
	"The endpoint gave up the exchange's call for its client's cancel (a legacy notifications/cancelled, the end of its session): its connection task's wait ends without a reply."
	| queue |
	queue := exchanges at: anExchange ifAbsent: [ ^ self ].
	exchanges removeKey: anExchange.
	self put: (McpHttpItem kind: #ended) on: queue
]

{ #category : #carrying }
McpHttp >> put: anItem on: aQueue [
	"Put anItem on a reply queue as its one producer, never waiting: dropped when the queue is full (its connection task, which takes every item within a poll, is gone)."
	aQueue isFull ifFalse: [ aQueue nextPut: anItem ]
]

{ #category : #serving }
McpHttp >> endExchanges [
	"At the end of serving: every exchange still waiting answered that the server stopped."
	exchanges valuesDo: [ :queue | self put: (McpHttpItem kind: #stopped) on: queue ].
	exchanges := Dictionary new
]
