"The HTTP/1.1 and WebSocket server of ADR-008, bound to 127.0.0.1, and since milestone M3 the behaviour of the listener actor (ADR-017 J). The process that configures a server binds it (start) and hands the bound listener to a new actor (spawnListener, which answers the actor's reference): the actor's init turn rebuilds the server from an HttpListenerSpec — the listener's handle, the port, the token text, the assets directory and the session class, all values — and every later turn is one serving slice, serveNext: accept the next connection if one arrives within acceptWaitMillis (netAccept parks the turn, ADR-011 B.3) and spawn one Task for it — a ConnectionTask that reads the request, checks the session token, serves the asset or upgrades to a WebSocket and runs the session (ToolSession for the tools) —, forget the connections whose task has ended, and end the turn by sending serveNext to the actor itself: a later-message continuation (§15.9.4), so a message accepted meanwhile is served between two slices. That is how #stop arrives — from manytalk serve (a stop line or the end of its standard input, Executor::send_to_actor) or from the page (the server.stop operation): stop cancels every connection task (ADR-011 B.4: the request is delivered at the task's park, and its ensure: block closes the socket) and closes the listener (shutDown), and the slice queued behind it closes the actor (Actor currentControl close; ADR-017 open question 7: a service stops itself), so nothing queued is discarded. A slice that fails is reported on the Transcript and serving goes on. cancelConnection: is a request served the same way (ADR-021 D.5; slice WS-E8.4): it cancels the one connection task whose process has the pid a session names — the task recorded its pid in its control cell when its session started — through the cancellation capability the table keeps, and answers #cancelled or #notFound; the cancelled task unwinds at its next send, backward jump or park, its ensure: blocks close the socket, and the page reconnects. It is a control of the server over its own capabilities, the server.* operations' kind (ADR-008), not a debug authority: nothing of the cancelled process is read, its objects stay its own (section 28.2).

Only values, shared references, actor references and a class cross into a connection task: the socket handle (a SmallInteger), the token text, the assets directory, the SharedReference of the connection's control cell (three cells: the state, the task's pid and, since slice WS-E9.0, the pid of the session's running evaluation), the session class, the listener actor's reference (server.stop sends it #stop, server.cancelConnection asks it cancelConnection:) and the sources writer's reference (manytalk serve --sources-dir's SourcesWriter actor, ADR-021 D.6; nil without the flag) — never the server, a block or a socket object. Each turn is a fresh process (§13.2), and a Task is owner-bound to the process that created it (ADR-011 C.5), so the connection table keeps what every later turn may use: the task's observation (a Future, isPending and awaitOutcome) and its CancellationCapability (ServerConnection); the table itself is actor-owned. Transcript output reaches the browser sessions without me: each ToolSession subscribes its own SharedQueue with the Transcript service (ADR-017 J). Request routing (the token-gated page, the public assets, the upgrade) is HttpRequestHandler's, which the tasks and the tests share; routeRequest: and handleConnection: forward to mine.

What follows: several tabs are served concurrently, and an evaluation that does not return blocks its own connection only; a stop takes effect within one slice (acceptTimeoutMillis). A plain server object (not an actor) keeps the M2 table protocol for the tests: accepted:, pruneFinished, shutDown, connectionCount, sessionCount.

Durable tool sessions (the administrator's decision D42, slice WS-E9.0; ADR-008 as amended). The connection table is also the table of the tool sessions: a connection task that upgraded to a WebSocket asks attach:handle:queue:token: — a request served between two slices — with the session id its page presented (or nil), its socket handle, the reference of a fresh request queue and a fresh SessionToken. A live session that presents that id (compared in constant time over every record, ServerConnection >> presents:) is handed the socket as a SessionRequest #attach on its queue — a reload reattaches to its session, and a second tab presenting the id takes it over — and the answer is #attached: the asking task leaves the socket open and ends. Otherwise — no id, an unknown one, a retired one — the asking task's own record becomes a new session (beSession:number:queue:) under the next session number, which is the answer; the task then runs the session. retireSession: forgets a session's id when its grace period has ended (its front process asks, ToolSession), cancelConnection: forgets it before it cancels the task, and cancelEvaluation: (server.cancelEvaluation, ADR-021 D.5's kind) hands a #cancelEvaluation to the session whose evaluation runs in the given process — its evaluator recorded the pid in cell 3 of the control cell — so that the session cancels its own evaluation: the cancellation capability of an evaluation stays with the session's front process, which made the request (ADR-011 C.5), and a session never holds another session's capability. reserveSessionNumber (slice WS-MC1a) hands the MCP endpoint the next session number for a workspace, so the tabs and the workspaces are numbered together. Under manytalk mcp --web-port (slice WS-MC1b) the endpoint also announces its workspaces (addMcpWorkspace:control:, removeMcpWorkspace:) and a queue for their cancels (adoptMcpCancels:), so that a tab's Cancel… of a workspace's evaluation, which no connection of mine runs, goes on that queue (cancelMcpEvaluation:) and the endpoint hands it to the workspace's session.

Under manytalk serve --mcp (ADR-035 C.5, D.3; slice WS-MC3) I carry the route of /mcp (mcpRoute:, an HttpMcpRoute: the MCP token's text, the endpoint inbox's reference, the exchange class) into the listener actor and every connection task, whose handler serves /mcp beside the page and /ws, and every handler knows the bound port, which its Host and Origin rules name. stop also puts the end of serving on the endpoint's inbox, without waiting, so that the endpoint closes every workspace with the server.

An agent's workspace has a handle for its calls and a number for people: I keep which number the endpoint gave to which handle, closed workspaces' too, and answer it to a tab's session (workspaceNumbers; ToolSession's server.workspaces), so that the page calls a workspace everywhere by its number.

The server's activity (ADR-035 K.3; slice WS-MV2). A session's Processes view subscribes a counting SharedQueue (subscribeActivity:, unsubscribeActivity:, one-way messages of ToolSession's activity.subscribe), and I put on it what happens to my sessions, as read-only records { kind. session number. role. name. wall-clock milliseconds }: a new session (#sessionOpened, attach:handle:queue:token:) and a retired one (#sessionClosed, retireSession:), an MCP workspace opened and closed (#workspaceOpened, #workspaceClosed: addMcpWorkspace:control:, removeMcpWorkspace:), and what the sessions note of their evaluations and test runs (noteActivity:: #evaluationStarted, #evaluationEnded, #evaluationCancelled); a queue with no room counts what it misses and is told by a gap mark (ServiceSubscribers' counting queues). Nothing of an evaluation is read: a kind, a number and a name.

The approvals in the page (ADR-035 K.4 item 6 as amended; the administrator's decision D142; slice WS-MV3b). The MCP endpoint serving this image gives me, at its start, the queue its approvals' answers go on (adoptMcpApprovals:) and tells me of every approval it asks and settles (approvalAsked:, approvalSettled:how:, one-way messages), which my ApprovalBoard keeps; a tab's session reads them (pendingApprovals), subscribes a counting queue for their changes (subscribeApprovals:) and answers one (answerApproval:decision:presenting:), which I take only from a live tab: the session id it presents must be a live session's of my table (sessionPresenting:, constant time), so that no evaluation, MCP workspace or other process answers for the user — the endpoint's own session and its workspaces are no records of mine. The answer goes on the endpoint's queue with the tab's session number, and the endpoint settles the approval. Since slice WS-MV7 (the administrator's decision D145) the endpoint tells me of the grants it records and ends (grantGiven:, grantEnded:how:), a tab's session lists them (standingGrants) and revokes one (revokeGrant:presenting:), taken from a live tab alone as an answer is.

Since slice WS-MV6 (the audit's group 7) my actor takes its protocol alone (listenerProtocol; acceptsActorMessage:, ADR-017's amendment on an actor's protocol) — no private method of mine, no instVarAt:put: or perform:with: —, and each request's arguments as plain data told by class without a message to them (SystemChange class >> classOf:): numbers, Symbols, Strings, the board's records as Arrays of values, references told by their class. I hold the ApprovalBoard and every tab's id, so that no object a program made runs a method of its class in my turns; an answer and a revocation still come only from a live tab presenting its id (sessionPresenting:, a String told by class)."
Class {
	#name : #HttpServer,
	#superclass : #IdentityObject,
	#instVars : [ 'port', 'listener', 'handler', 'running', 'connections', 'sourcesWriter', 'lastSession', 'mcpWorkspaces', 'mcpCancels', 'mcpRoute', 'activity', 'approvalBoard', 'workspaceNumbers' ],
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

{ #category : #'instance creation' }
HttpServer class >> newActorBehaviour: anHttpListenerSpec [
	"The init turn of the listener actor (ADR-017 E.1, J): the server over the listener the spawning process bound, configured like the spawning server; its first serving slice is queued as a message to the actor itself."
	"Since slice WS-MV3b the init turn first claims the listener the spawning process handed over (the spec's key): every later turn holds it as this actor."
	NetSocket claim: anHttpListenerSpec handle key: anHttpListenerSpec key.
	^ (self on: anHttpListenerSpec port token: (SessionToken withText: anHttpListenerSpec token))
		adoptListenerHandle: anHttpListenerSpec handle;
		assetsDir: anHttpListenerSpec assetsDir;
		sourcesWriter: anHttpListenerSpec sourcesWriter;
		sessionClass: anHttpListenerSpec sessionClass;
		mcpRoute: anHttpListenerSpec mcpRoute;
		beginServing;
		yourself
]

{ #category : #constants }
HttpServer class >> listenerProtocol [
	"The selectors my actor takes a turn of (acceptsActorMessage:; slice WS-MV6): what the host (stop), my own slices (serveNext), the connection tasks, the tabs' sessions and the MCP endpoint send me, and the barrier yourself. Every other is refused before it runs, whoever holds my reference."
	^ #(#serveNext #stop #cancelConnection: #attach:handle:queue:token: #attach:handle:key:queue:token: #retireSession: #cancelEvaluation: #adoptMcpCancels: #addMcpWorkspace:control: #removeMcpWorkspace: #workspaceNumbers #subscribeActivity: #unsubscribeActivity: #noteActivity: #adoptMcpApprovals: #approvalAsked: #approvalSettled:how: #pendingApprovals #showsApprovals #tabEvaluations #port #subscribeApprovals: #unsubscribeApprovals: #answerApproval:decision:presenting: #grantGiven: #grantEnded:how: #standingGrants #revokeGrant:presenting: #reserveSessionNumber #isRunning #yourself)
]

{ #category : #constants }
HttpServer class >> approvalsProtocol [
	"Of listenerProtocol, what asks for and gives the user's approval: a tab's session and the MCP endpoint send it, never an evaluation of a workspace, which would answer for the user."
	^ #(#adoptMcpApprovals: #approvalAsked: #approvalSettled:how: #answerApproval:decision:presenting: #grantGiven: #grantEnded:how: #revokeGrant:presenting:)
]

{ #category : #constants }
HttpServer class >> listenerName [
	"The name of the listener actor: its turns' processes carry it, so the processes tool lists the turn serving the listener under it."
	^ 'web server'
]

{ #category : #constants }
HttpServer class >> workspaceNumbersLimit [
	"How many workspaces' numbers I keep, those of closed ones among them (noteWorkspace:control:)."
	^ 256
]

{ #category : #constants }
HttpServer class >> acceptTimeoutMillis [
	"How long one serving slice waits for a connection: what bounds the time a #stop waits for the slice in progress."
	^ 250
]

{ #category : #constants }
HttpServer class >> pollTimeoutMillis [
	"How long one read poll of a connection task lasts: the head wait of a fresh connection and the poll of a session between two messages, which bounds how soon a session notices its transcript queue."
	^ 20
]

{ #category : #initialization }
HttpServer >> setPort: aPort token: aSessionToken [
	port := aPort.
	handler := HttpRequestHandler token: aSessionToken.
	handler port: aPort.
	running := false.
	connections := OrderedCollection new.
	mcpWorkspaces := OrderedCollection new.
	workspaceNumbers := OrderedCollection new
]

{ #category : #initialization }
HttpServer >> adoptListenerHandle: aHandle [
	"Serve the listener another process bound and handed over as its SmallInteger handle."
	listener := NetListener onHandle: aHandle port: port
]

{ #category : #accessing }
HttpServer >> port [
	"The configured port, or the bound one once started; a request of the MCP endpoint too, which tells the tools' port from those of the programs."
	^ port
]

{ #category : #accessing }
HttpServer >> token [
	^ handler token
]

{ #category : #accessing }
HttpServer >> url [
	"The URL that opens the tool page: 127.0.0.1, the port, and the session token as the query parameter. The one place the token appears in clear; manytalk serve prints it once."
	^ handler token urlForPort: port
]

{ #category : #accessing }
HttpServer >> handler [
	"The request handler the connection tasks are configured like: token, assets directory, session class."
	^ handler
]

{ #category : #accessing }
HttpServer >> assetsDir [
	"The directory the assets are served from instead of the embedded WebAssets, or nil."
	^ handler assetsDir
]

{ #category : #accessing }
HttpServer >> assetsDir: aPathStringOrNil [
	"Serve the files of the directory named by aPathStringOrNil (absolute, as the host resolved it) instead of the embedded assets; nil restores the embedded ones. The host grants the image read access to that directory only (SystemFile)."
	handler assetsDir: aPathStringOrNil
]

{ #category : #accessing }
HttpServer >> sourcesWriter [
	"The reference of the SourcesWriter actor every connection task hands its session (manytalk serve --sources-dir, ADR-021 D.6), or nil."
	^ sourcesWriter
]

{ #category : #accessing }
HttpServer >> sourcesWriter: aWriterReferenceOrNil [
	"The sources writer's reference the connection tasks hand their sessions: an ActorReference (a protocol object, admissible at every boundary) or nil."
	sourcesWriter := aWriterReferenceOrNil
]

{ #category : #accessing }
HttpServer >> sessionClass [
	^ handler sessionClass
]

{ #category : #accessing }
HttpServer >> sessionClass: aClassOrNil [
	"The class whose on: builds the session of each authenticated WebSocketConnection inside its connection task (HttpRequestHandler >> sessionClass:); nil declines every upgrade."
	handler sessionClass: aClassOrNil
]

{ #category : #accessing }
HttpServer >> mcpRoute [
	"The route of /mcp under manytalk serve --mcp (an HttpMcpRoute), or nil."
	^ mcpRoute
]

{ #category : #accessing }
HttpServer >> mcpRoute: anHttpMcpRouteOrNil [
	"Serve /mcp through anHttpMcpRouteOrNil (ADR-035 C.5): the handler and every connection task's check the MCP token and hand each exchange to the endpoint's inbox; nil serves no /mcp."
	mcpRoute := anHttpMcpRouteOrNil.
	handler mcpRoute: anHttpMcpRouteOrNil
]

{ #category : #accessing }
HttpServer >> connectionCount [
	"How many connections the table holds: tasks spawned and not yet forgotten."
	^ connections size
]

{ #category : #accessing }
HttpServer >> sessionCount [
	"How many of the connections have been upgraded and run a session, as their control cells report."
	^ connections count: [:each | each hasSession]
]

{ #category : #testing }
HttpServer >> isRunning [
	"Whether the listener actor serves: from its init turn until stop."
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
		port := listener port.
		handler port: port ]
]

{ #category : #lifecycle }
HttpServer >> spawnListener [
	"Bind if not yet started, then hand the bound listener to a new listener actor (ADR-017 J) named listenerName, and answer the actor's reference: what #stop is sent to. Its spec carries values only (HttpListenerSpec); I keep nothing of the listener, which the actor closes when it stops."
	| spec reference |
	self start.
	spec := HttpListenerSpec handle: listener handle port: port token: handler token text assetsDir: handler assetsDir sourcesWriter: sourcesWriter sessionClass: handler sessionClass mcpRoute: mcpRoute key: (NetSocket handOver: listener handle).
	reference := (Actor spawn: self class with: (ActorSpec build: [ :actorSpec |
		actorSpec name: self class listenerName; arguments: spec ])) reference.
	listener := nil.
	^ reference
]

{ #category : #lifecycle }
HttpServer >> beginServing [
	"The init turn's last step: mark the server running and queue the first slice."
	running := true.
	Actor current send: #serveNext
]

{ #category : #lifecycle }
HttpServer >> serveNext [
	"One serving slice, a turn of the listener actor (ADR-017 J): serveOnce, then the continuation — serveNext sent to the actor itself, a later message (§15.9.4), so whatever was accepted meanwhile (a #stop) is served first. A slice that fails is reported on the Transcript and serving goes on. Once stopped, this turn closes the actor instead: it is the last message, so nothing is discarded (§15.7)."
	running ifFalse: [ ^ Actor currentControl close ].
	[ self serveOnce ] on: Error do: [ :error | self reportSliceFailure: error ].
	Actor current send: #serveNext
]

{ #category : #lifecycle }
HttpServer >> serveOnce [
	"One slice: accept a connection if one arrives within the wait and spawn its task, then forget the finished tasks."
	self acceptOne.
	self pruneFinished
]

{ #category : #lifecycle }
HttpServer >> stop [
	"Stop serving (ADR-008, ADR-017 J): mark the server stopped and shut it down — every connection task is cancelled and the listener closed. Sent as a message to the listener actor (manytalk serve on a stop line or the end of its input, the server.stop operation), it is served between two slices, and the slice queued behind it closes the actor. Under --mcp the endpoint is told the end of serving (endMcp), so that it closes every workspace with the server (ADR-035 C.5)."
	running := false.
	self shutDown.
	self writeOwed.
	self endMcp
]

{ #category : #lifecycle }
HttpServer >> writeOwed [
	"The sources writer's last turn: what an earlier save could not write, written now or named on the Transcript (SourcesWriter >> writeOwedAtTheEnd)."
	sourcesWriter isNil ifTrue: [ ^ self ].
	[ | missing |
	missing := (sourcesWriter request: #writeOwedAtTheEnd) value at: 2.
	missing do: [ :each | Transcript show: each, String cr ].
	"The server ends with this turn, and the text is to be out by then."
	missing isEmpty ifFalse: [ Transcript flush ] ]
		on: Error
		do: [ :error | error return: nil ]
]

{ #category : #lifecycle }
HttpServer >> endMcp [
	"Put the end of serving on the MCP endpoint's inbox (the route's exchange class names it), as one of its producers, without waiting: an inbox left full by an endpoint that no longer reads is not waited for, and the host's grace ends that endpoint with the process."
	mcpRoute isNil ifTrue: [ ^ self ].
	[ | inbox |
	  inbox := SharedQueue on: mcpRoute inbox.
	  inbox isFull ifFalse: [ inbox nextPut: mcpRoute exchangeClass endOfServing ] ] on: Error do: [ :error | error return: nil ]
]

{ #category : #'actor behaviour' }
HttpServer >> acceptsActorMessage: aSelector [
	"As the listener actor's behaviour, a turn of my protocol alone (listenerProtocol; slice WS-MV6), and of approvalsProtocol from no evaluation of a workspace."
	((self class approvalsProtocol includes: aSelector) and: [ ChangeJournal isSentByWorkspaceEvaluation ]) ifTrue: [ ^ false ].
	^ self class listenerProtocol includes: aSelector
]

{ #category : #'plain data' }
HttpServer >> isPlainInteger: anObject [
	"Whether anObject is an Integer, told by its class without a message to it (slice WS-MV6): a pid, a session number, an approval's number."
	| class |
	class := SystemChange classOf: anObject.
	^ class == SmallInteger or: [ class == LargeInteger ]
]

{ #category : #'plain data' }
HttpServer >> isPlainQueue: anObject [
	"Whether anObject is the SharedReference of a SharedQueue, told by its class (slice WS-MV6)."
	^ (SystemChange classOf: anObject) == SharedReference
]

{ #category : #lifecycle }
HttpServer >> cancelConnection: aPid [
	"server.cancelConnection (ADR-021 D.5; slice WS-E8.4), a request to the listener actor: cancel the connection task whose process has aPid — the pid its task recorded in its control cell when its session started — through the cancellation capability the table keeps (ADR-011 B.4: delivered at the task's next send, backward jump or park; its ensure: blocks close the socket), and answer #cancelled; #notFound when no connection of this server has that pid. A control of the server over its own capabilities, not a debug authority: nothing of the cancelled process is read (section 28.2). The session refuses its own connection before it asks (ToolSession)."
	| record |
	(self isPlainInteger: aPid) ifFalse: [ ^ #notFound ].
	record := connections detect: [ :each | each pid = aPid ] ifNone: [ nil ].
	record isNil ifTrue: [ ^ #notFound ].
	record retireSession.
	record cancel.
	^ #cancelled
]

{ #category : #sessions }
HttpServer >> attach: aPresentedIdOrNil handle: aHandle queue: aQueueReference token: aSessionToken [
	"A connection task's request after its WebSocket upgrade (the owner's decision D42, slice WS-E9.0): attach the socket aHandle to the live session whose id aPresentedIdOrNil is — handed to its front process as a SessionRequest #attach on its queue, answering #attached (the asking task leaves the socket open and ends), or #busy when that queue is full — or else make the asking task's record a new session with the id aSessionToken, its queue aQueueReference and the next session number, which is the answer. #unknown when no record holds aHandle (a test's request, or a task forgotten meanwhile)."
	| record requester |
	((self isPlainInteger: aHandle) and: [ (self isPlainQueue: aQueueReference) and: [ (SystemChange classOf: aSessionToken) == SessionToken ] ]) ifFalse: [ ^ #unknown ].
	record := self sessionPresenting: aPresentedIdOrNil.
	(record notNil and: [ record isFinished not ]) ifTrue: [
		^ (record hand: (SessionRequest attach: aHandle))
			ifTrue: [ #attached ]
			ifFalse: [ #busy ] ].
	requester := connections detect: [ :each | each handle = aHandle ] ifNone: [ nil ].
	requester isNil ifTrue: [ ^ #unknown ].
	lastSession := (lastSession ifNil: [ 0 ]) + 1.
	requester beSession: aSessionToken number: lastSession queue: aQueueReference.
	self publishActivity: { #sessionOpened. lastSession. #tab. nil }.
	^ lastSession
]

{ #category : #sessions }
HttpServer >> attach: aPresentedIdOrNil handle: aHandle key: aKeyOrNil queue: aQueueReference token: aSessionToken [
	"attach:handle:queue:token: whose socket the asking task handed over (slice WS-MV3b): a live session presenting the id is handed the socket with aKeyOrNil, which it claims."
	| record |
	((self isPlainInteger: aHandle) and: [ aKeyOrNil == nil or: [ (SystemChange classOf: aKeyOrNil) == ByteArray or: [ (SystemChange classOf: aKeyOrNil) == String ] ] ]) ifFalse: [ ^ #unknown ].
	record := self sessionPresenting: aPresentedIdOrNil.
	(record notNil and: [ record isFinished not ]) ifTrue: [
		^ (record hand: (SessionRequest attach: aHandle key: aKeyOrNil))
			ifTrue: [ #attached ]
			ifFalse: [ #busy ] ].
	^ self attach: nil handle: aHandle queue: aQueueReference token: aSessionToken
]

{ #category : #sessions }
HttpServer >> sessionPresenting: aStringOrNil [
	"The record of the live session whose id is aStringOrNil, or nil: every record is compared, each in constant time (ServerConnection >> presents:), so that the time taken tells nothing of the presented text."
	| var found |
	"Since slice WS-MV6 told by its class without a message to it: the presented id comes from a
	tab's session, or from whoever holds my reference."
	(SystemChange classOf: aStringOrNil) == String ifFalse: [ ^ nil ].
	found := nil.
	connections do: [ :each | (each presents: aStringOrNil) ifTrue: [ found := each ] ].
	^ found
]

{ #category : #sessions }
HttpServer >> retireSession: aPid [
	"A session's front process, the pid it recorded, asks to be forgotten once its grace period has ended with no connection and no evaluation (ToolSession): its id attaches nothing any more, so a later connection presenting it starts a new session. Answers #retired, or #notFound."
	| record |
	(self isPlainInteger: aPid) ifFalse: [ ^ #notFound ].
	record := connections detect: [ :each | each pid = aPid and: [ each isSession ] ] ifNone: [ nil ].
	record isNil ifTrue: [ ^ #notFound ].
	record retireSession.
	self publishActivity: { #sessionClosed. record number. #tab. nil }.
	^ #retired
]

{ #category : #sessions }
HttpServer >> cancelEvaluation: aPid [
	"server.cancelEvaluation of another tab's evaluation (the administrator's decision D42, slice WS-E9.0): hand a #cancelEvaluation to the session whose evaluation runs in the process aPid — its evaluator recorded the pid in the control cell's third cell —, whose front process cancels its own evaluation through the request it made; the session, its socket, its other tools and its inspector's objects go on. Since slice WS-MC1b (ADR-035 C.4; WS-MC1a's departure 12) an MCP workspace's evaluation on this image too: the pid goes on the MCP endpoint's queue, and the endpoint hands the cancel to the workspace's session (cancelMcpEvaluation:). Answers #cancelled, #notFound when no session's evaluation runs in aPid, #busy when that session's queue is full. A control of the server, the server.* kind (ADR-008), not a debug authority: nothing of the evaluation is read (section 28.2)."
	| record |
	(self isPlainInteger: aPid) ifFalse: [ ^ #notFound ].
	record := connections detect: [ :each | each queue notNil and: [ each evaluationPid = aPid ] ] ifNone: [ nil ].
	record isNil ifTrue: [ ^ self cancelMcpEvaluation: aPid ].
	^ (record hand: (SessionRequest cancelEvaluation: aPid))
		ifTrue: [ #cancelled ]
		ifFalse: [ #busy ]
]

{ #category : #'mcp workspaces' }
HttpServer >> adoptMcpCancels: aQueueReferenceOrNil [
	"A request of the MCP endpoint serving this image beside the tabs (manytalk mcp --web-port; ADR-035 C.4; slice WS-MC1b): the SharedReference of the queue its workspaces' cancels go on — my turns its one producer, the endpoint its one consumer —, or nil. Answers true."
	(aQueueReferenceOrNil == nil or: [ self isPlainQueue: aQueueReferenceOrNil ]) ifFalse: [ ^ false ].
	mcpCancels := aQueueReferenceOrNil.
	^ true
]

{ #category : #'mcp workspaces' }
HttpServer >> addMcpWorkspace: aNumber control: aControl [
	"A request of the MCP endpoint: a workspace it opened, its session number and its control cell, from whose third cell I read the pid of the evaluation it runs (as a tab's, ServerConnection >> evaluationPid). No connection of mine: the workspace is the endpoint's. Answers true."
	((self isPlainInteger: aNumber) and: [ (self isPlainQueue: aControl) or: [ (SystemChange isArray: aControl) and: [ SystemChange isPlainData: aControl ] ] ]) ifFalse: [ ^ false ].
	mcpWorkspaces := (mcpWorkspaces reject: [ :each | (each at: 1) = aNumber ]) addLast: { aNumber. aControl }; yourself.
	self noteWorkspace: aNumber control: aControl.
	self publishActivity: { #workspaceOpened. aNumber. #mcp. nil }.
	^ true
]

{ #category : #'mcp workspaces' }
HttpServer >> noteWorkspace: aNumber control: aControl [
	"Keep which number the workspace has whose handle the endpoint wrote into its control cell's fourth cell, the last workspaceNumbersLimit of them: a change record names its workspace by the handle, also after the workspace was closed, and a person knows it by its number."
	| handle |
	(aControl size >= 4 and: [ SystemChange isPlainText: (aControl at: 4) ]) ifFalse: [ ^ self ].
	handle := SystemChange freshText: (aControl at: 4).
	(workspaceNumbers anySatisfy: [ :each | (each at: 1) = handle ]) ifTrue: [ ^ self ].
	workspaceNumbers addLast: { handle. aNumber } asReadOnlyCopy.
	workspaceNumbers size > self class workspaceNumbersLimit ifTrue: [ workspaceNumbers removeFirst ]
]

{ #category : #'mcp workspaces' }
HttpServer >> workspaceNumbers [
	"A request of a tab's session (server.workspaces): the agents' workspaces of this run, open and closed, oldest first, as read-only { handle. session number }."
	^ workspaceNumbers asArray asReadOnlyCopy
]

{ #category : #'mcp workspaces' }
HttpServer >> removeMcpWorkspace: aNumber [
	"A message of the MCP endpoint: the workspace of session aNumber was closed."
	(self isPlainInteger: aNumber) ifFalse: [ ^ self ].
	mcpWorkspaces := mcpWorkspaces reject: [ :each | (each at: 1) = aNumber ].
	self publishActivity: { #workspaceClosed. aNumber. #mcp. nil }
]

{ #category : #activity }
HttpServer >> activity [
	"The subscribers of the server's activity: counting queues of the sessions whose Processes view listens (ADR-035 K.3; slice WS-MV2)."
	^ activity ifNil: [ activity := ServiceSubscribers sending: #activity: ]
]

{ #category : #activity }
HttpServer >> subscribeActivity: aQueueReference [
	"A session's message (ToolSession >> subscribeActivity:; ADR-035 K.3, slice WS-MV2): put what happens to the server's sessions on the SharedQueue aQueueReference names — a session or an MCP workspace opened or closed, an evaluation or a test run started, ended or cancelled — as records { kind. session number. role. name. wall-clock milliseconds }, counting what it has no room for (an Integer gap mark before the next record), my turns its one producer. Something that is no queue's reference is ignored."
	(ServiceSubscribers isSubscriber: aQueueReference) ifFalse: [ ^ self ].
	(self isPlainQueue: aQueueReference) ifFalse: [ ^ self ].
	self activity addCounting: aQueueReference
]

{ #category : #activity }
HttpServer >> unsubscribeActivity: aQueueReference [
	"A session's message: drop its activity queue."
	(self isPlainQueue: aQueueReference) ifFalse: [ ^ self ].
	self activity remove: aQueueReference
]

{ #category : #activity }
HttpServer >> noteActivity: aRecord [
	"A session's message (ToolSession >> noteActivity:): { kind. session number. role. name } — #evaluationStarted, #evaluationEnded or #evaluationCancelled —, published with the time I took it. Anything else is ignored."
	"Since slice WS-MV6 an Array of plain values, told by class (SystemChange class >> isPlainData:), whose kind is a Symbol: it goes on to every tab's queue."
	((SystemChange isPlainData: aRecord) and: [ (SystemChange isArray: aRecord) and: [ aRecord size = 4 and: [ (SystemChange classOf: (aRecord at: 1)) == Symbol ] ] ]) ifFalse: [ ^ self ].
	self approvals noteActivity: aRecord.
	self publishActivity: aRecord asArray asReadOnlyCopy
]

{ #category : #activity }
HttpServer >> publishActivity: aRecord [
	"Put { kind. session. role. name } and the wall clock's milliseconds now on every activity queue, as a read-only Array (values alone cross into the sessions)."
	activity isNil ifTrue: [ ^ self ].
	activity isEmpty ifTrue: [ ^ self ].
	activity publish: (aRecord, { SystemClock wallMillis }) asReadOnlyCopy
]

{ #category : #approvals }
HttpServer >> approvals [
	"The approvals the MCP endpoint asks on this image (slice WS-MV3b)."
	^ approvalBoard ifNil: [ approvalBoard := ApprovalBoard new ]
]

{ #category : #approvals }
HttpServer >> adoptMcpApprovals: aQueueReferenceOrNil [
	"A request of the MCP endpoint (slice WS-MV3b; D142): the SharedReference of the queue the page's answers to its approvals go on — my turns its one producer, the endpoint its one consumer —, or nil at its stop, which clears the board. Answers true."
	(aQueueReferenceOrNil == nil or: [ self isPlainQueue: aQueueReferenceOrNil ]) ifFalse: [ ^ false ].
	self approvals adoptAnswers: aQueueReferenceOrNil.
	^ true
]

{ #category : #approvals }
HttpServer >> approvalAsked: aRecord [
	"A one-way message of the MCP endpoint: an approval it asks, a read-only record (McpApproval >> boardRecord), for the page."
	self approvals asked: aRecord
]

{ #category : #approvals }
HttpServer >> approvalSettled: aNumber how: aSymbol [
	"A one-way message of the MCP endpoint: approval aNumber is no longer answerable."
	((self isPlainInteger: aNumber) and: [ (SystemChange classOf: aSymbol) == Symbol ]) ifFalse: [ ^ self ].
	self approvals settled: aNumber how: aSymbol
]

{ #category : #approvals }
HttpServer >> pendingApprovals [
	"A request of a tab's session (approvals.list): the approvals the endpoint asked and has not settled, read-only records."
	^ self approvals pending
]

{ #category : #approvals }
HttpServer >> showsApprovals [
	"A request of the MCP endpoint: whether a page is open that shows an approval (ApprovalBoard >> isShown)."
	^ self approvals isShown
]

{ #category : #approvals }
HttpServer >> tabEvaluations [
	"A request of the MCP endpoint: what the tabs have evaluated in this image (ApprovalBoard >> tabEvaluations)."
	^ self approvals tabEvaluations
]

{ #category : #approvals }
HttpServer >> subscribeApprovals: aQueueReference [
	"A tab's session's one-way message (approvals.subscribe): put every change of the approvals on its counting queue."
	(self isPlainQueue: aQueueReference) ifFalse: [ ^ self ].
	self approvals subscribe: aQueueReference
]

{ #category : #approvals }
HttpServer >> unsubscribeApprovals: aQueueReference [
	"A tab's session's one-way message: drop its approvals queue."
	(self isPlainQueue: aQueueReference) ifFalse: [ ^ self ].
	self approvals unsubscribe: aQueueReference
]

{ #category : #approvals }
HttpServer >> answerApproval: aNumber decision: aDecision presenting: aSessionIdOrNil [
	"A request of a tab's session (approvals.answer; slice WS-MV3b, D142): the user's answer, #yes or #no, to approval aNumber, taken only when aSessionIdOrNil is the id of a live tab session of mine (sessionPresenting:, compared in constant time over every record) — #refused otherwise, nothing taken —, then the board's answer: #taken, #notFound, #answered, #unavailable or #busy (ApprovalBoard >> answer:decision:by:)."
	| record |
	record := self sessionPresenting: aSessionIdOrNil.
	(record isNil or: [ record isSession not ]) ifTrue: [ ^ #refused ].
	((self isPlainInteger: aNumber) and: [ (SystemChange classOf: aDecision) == Symbol ]) ifFalse: [ ^ #notFound ].
	^ self approvals answer: aNumber decision: aDecision by: record number
]

{ #category : #approvals }
HttpServer >> grantGiven: aRecord [
	"A one-way message of the MCP endpoint (slice WS-MV7; the administrator's decision D145): a grant it recorded — a Claude Code session may replace other writers' versions without asking —, a read-only record (McpEndpoint >> boardRecordOfGrant:), for the page."
	self approvals granted: aRecord
]

{ #category : #approvals }
HttpServer >> grantEnded: aNumber how: aSymbol [
	"A one-way message of the MCP endpoint: grant aNumber ended (#revoked, #ended, #closed)."
	((self isPlainInteger: aNumber) and: [ (SystemChange classOf: aSymbol) == Symbol ]) ifFalse: [ ^ self ].
	self approvals grantEnded: aNumber how: aSymbol
]

{ #category : #approvals }
HttpServer >> standingGrants [
	"A request of a tab's session (approvals.list, approvals.subscribe): the grants in force, read-only records."
	^ self approvals grants
]

{ #category : #approvals }
HttpServer >> revokeGrant: aNumber presenting: aSessionIdOrNil [
	"A request of a tab's session (approvals.revoke; slice WS-MV7, D145): the user's revocation of grant aNumber, taken only from a live tab of mine as an answer is (sessionPresenting:) — #refused otherwise —, then the board's: #taken, #notFound, #unavailable or #busy (ApprovalBoard >> revoke:by:)."
	| record |
	record := self sessionPresenting: aSessionIdOrNil.
	(record isNil or: [ record isSession not ]) ifTrue: [ ^ #refused ].
	(self isPlainInteger: aNumber) ifFalse: [ ^ #notFound ].
	^ self approvals revoke: aNumber by: record number
]

{ #category : #'mcp workspaces' }
HttpServer >> cancelMcpEvaluation: aPid [
	"A tab's cancel of an MCP workspace's evaluation: when a workspace the endpoint announced runs it, aPid goes on the endpoint's queue, and the endpoint hands it to the workspace's session, which cancels its own evaluation (ADR-011 C.5: the capability stays with the session). Answers #cancelled, #busy when the queue is full, #notFound when no workspace runs aPid."
	| record queue |
	mcpCancels isNil ifTrue: [ ^ #notFound ].
	(self isPlainInteger: aPid) ifFalse: [ ^ #notFound ].
	record := mcpWorkspaces detect: [ :each | | control | control := each at: 2. control size >= 3 and: [ (control at: 3) = aPid ] ] ifNone: [ nil ].
	record isNil ifTrue: [ ^ #notFound ].
	queue := SharedQueue on: mcpCancels.
	queue isFull ifTrue: [ ^ #busy ].
	queue nextPut: aPid.
	^ #cancelled
]

{ #category : #'mcp workspaces' }
HttpServer >> mcpWorkspaceNumbers [
	"The session numbers of the MCP workspaces the endpoint announced, for the tests."
	^ (mcpWorkspaces collect: [ :each | each at: 1 ]) asArray
]

{ #category : #sessions }
HttpServer >> reserveSessionNumber [
	"A request of the MCP endpoint serving this image beside the tabs (ADR-035 C.4; slice WS-MC1a): the next session number, counted with the tabs' (attach:handle:queue:token:), for a workspace's durable session — so that a tab and a workspace never show as the same session <n> in the Processes view. No record is made: the workspace is the endpoint's, not a connection of mine."
	lastSession := (lastSession ifNil: [ 0 ]) + 1.
	^ lastSession
]

{ #category : #sessions }
HttpServer >> sessionNumbers [
	"The numbers of the live sessions in the table, for the tests."
	^ (connections select: [ :each | each isSession ]) collect: [ :each | each number ]
]

{ #category : #lifecycle }
HttpServer >> addConnection: aServerConnection [
	"Add a record to the connection table as accepted: does for a spawned task; for the tests, which build the record over a task of their own. Answers the record."
	connections add: aServerConnection.
	^ aServerConnection
]

{ #category : #lifecycle }
HttpServer >> shutDown [
	"Cancel every connection task (ADR-011 B.4: the request is delivered at the task's park and its ensure: block closes the socket), forget them and close the listener."
	connections do: [:each | each cancel].
	connections := OrderedCollection new.
	listener isNil ifFalse: [
		listener close.
		listener := nil ]
]

{ #category : #announcing }
HttpServer >> announceOn: aTranscript [
	"Print the URL with the session token once, for a server started from Smalltalk (WebTools serveOn:); manytalk serve prints url itself."
	handler token announceOn: aTranscript port: port
]

{ #category : #accepting }
HttpServer >> acceptWaitMillis [
	"How long acceptOne waits for a connection: one slice."
	^ self class acceptTimeoutMillis
]

{ #category : #accepting }
HttpServer >> acceptOne [
	"Accept the next connection if one arrives in time, and spawn its task."
	| socket |
	socket := listener acceptTimeout: self acceptWaitMillis.
	socket isNil ifFalse: [ self accepted: socket handle ]
]

{ #category : #accepting }
HttpServer >> accepted: aHandle [
	"Register a freshly accepted connection, aHandle being the SmallInteger mt-net answered: create its control cell (three cells: the state, #request until the task upgrades it to #session; the task's pid, which the task records then; and, since slice WS-E9.0, the pid of the session's running evaluation, which its evaluator records), spawn the task, and record its observation and its cancellation capability — what every later turn may use (ServerConnection). Public for the tests, which pass a handle no socket answers to."
	| control record |
	control := SharedStorage size: 3 initial: nil.
	control at: 1 put: #request.
	record := ServerConnection onHandle: aHandle control: control.
	record task: (self
		spawnTaskOn: aHandle
		key: (NetSocket handOver: aHandle)
		token: handler token text
		assetsDir: handler assetsDir
		control: control
		sessionClass: handler sessionClass
		listener: Actor current
		sourcesWriter: sourcesWriter
		port: port
		mcpRoute: mcpRoute).
	connections add: record.
	^ record
]

{ #category : #accepting }
HttpServer >> spawnTaskOn: aHandle token: aTokenText assetsDir: aPathStringOrNil control: aControlReference sessionClass: aClassOrNil listener: aListenerOrNil sourcesWriter: aWriterOrNil [
	"As spawnTaskOn:token:assetsDir:control:sessionClass:listener:sourcesWriter:port:mcpRoute: with my port and no MCP route."
	^ self spawnTaskOn: aHandle token: aTokenText assetsDir: aPathStringOrNil control: aControlReference sessionClass: aClassOrNil listener: aListenerOrNil sourcesWriter: aWriterOrNil port: port mcpRoute: nil
]

{ #category : #accepting }
HttpServer >> spawnTaskOn: aHandle token: aTokenText assetsDir: aPathStringOrNil control: aControlReference sessionClass: aClassOrNil listener: aListenerOrNil sourcesWriter: aWriterOrNil port: aPort mcpRoute: aRouteOrNil [
	"As spawnTaskOn:key:… without a key: the task claims nothing (the tests' handles)."
	^ self spawnTaskOn: aHandle key: nil token: aTokenText assetsDir: aPathStringOrNil control: aControlReference sessionClass: aClassOrNil listener: aListenerOrNil sourcesWriter: aWriterOrNil port: aPort mcpRoute: aRouteOrNil
]

{ #category : #accepting }
HttpServer >> spawnTaskOn: aHandle key: aKeyOrNil token: aTokenText assetsDir: aPathStringOrNil control: aControlReference sessionClass: aClassOrNil listener: aListenerOrNil sourcesWriter: aWriterOrNil port: aPort mcpRoute: aRouteOrNil [
	"The connection's Task (ADR-011 H.5). The spawned block imports my arguments only — immutable bindings holding a SmallInteger, the key that hands the socket over to the task (slice WS-MV3b: a String or nil), a String, a String or nil, a SharedReference, a class or nil, two ActorReferences or nil, the bound port and the route of /mcp (a value) or nil, all admissible at the boundary (ADR-011 C.5, ADR-017 A.1) — and never self; the task builds its own ConnectionTask over them, which claims the socket first."
	^ Task execute: [ ((ConnectionTask onHandle: aHandle token: aTokenText assetsDir: aPathStringOrNil controlReference: aControlReference sessionClass: aClassOrNil listener: aListenerOrNil sourcesWriter: aWriterOrNil) port: aPort; mcpRoute: aRouteOrNil; key: aKeyOrNil; yourself) run ]
]

{ #category : #serving }
HttpServer >> pruneFinished [
	"Forget every connection whose task has ended (its ensure: block closed the socket). A task that failed is reported on the Transcript."
	connections copy do: [:each |
		each isFinished ifTrue: [
			self reportFailureOf: each.
			connections remove: each ifAbsent: [ nil ] ] ]
]

{ #category : #serving }
HttpServer >> reportFailureOf: aServerConnection [
	"Write one line about a connection task that ended in failure (a bug in the server code: network failures end a task normally) to the Transcript."
	| outcome description |
	outcome := aServerConnection outcome.
	outcome isFailed ifFalse: [ ^ self ].
	description := outcome failureDescription.
	Transcript show: 'connection ', aServerConnection handle printString, ' failed: ', description tag asString,
		(description messageText isNil ifTrue: [ '' ] ifFalse: [ ': ', description messageText ]), String cr
]

{ #category : #serving }
HttpServer >> reportSliceFailure: anError [
	"Write one line about a serving slice that failed to the Transcript; the next slice follows."
	Transcript show: self class listenerName, ': a serving slice failed: ', anError description, String cr
]

{ #category : #routing }
HttpServer >> routeRequest: aRequest [
	"The response for aRequest, or nil for a valid, authenticated WebSocket upgrade of /ws (HttpRequestHandler)."
	^ handler routeRequest: aRequest
]

{ #category : #serving }
HttpServer >> handleConnection: aSocket [
	"Serve one request on aSocket to completion in the calling process, as a connection task would (HttpRequestHandler): nil, or the session of an upgraded connection."
	^ handler handleConnection: aSocket
]
