"The MCP endpoint's carrier under manytalk mcp (ADR-035 C.1, C.3, J.9; slice WS-MC1b): standard input and standard output, one JSON-RPC message a line, through the host's line channel (SystemStdio: the primitives stdioReadLine and stdioWriteLine, which the host grants under manytalk mcp alone). Rust moves the lines; I hand each to the endpoint and put each message it sends on the output — standard output carries nothing else. The Transcript does not pass me: the host copies it to standard error itself, and the endpoint keeps its buffer.

The host evaluates sourcesDir:applicationPackages:webPort:kept:token:profile:host: first, in a fresh process: the sources writer over the granted sources root (none without a project), with a web port the listener of the browser tools on 127.0.0.1 sharing that writer — since slice WS-MC5 on the port and with the page's token the host keeps across the image's restarts, so that an open tab reconnects to the new image by itself (browserToolsOn:token:writer:fallBack:) —, so that the developer watches the agent's image, and a carrier holding them, answered as { the carrier. the browser tools' URL with its token, or nil. the listener's reference, or nil }. The host writes the URL to --token-file, hands it to the default browser with --open (manytalk mcp --open or --browser on, the first image alone; slice WS-CC3), never to an output, and re-arms the same process with my serve: the endpoint and its workspaces are that process's, as an endpoint is process-owned. serve runs the endpoint over me as its inbox (isEmpty and next, McpEndpoint >> serveInbox:) until the input ends — the client closed standard input, or SIGINT or SIGTERM arrived (the host's channel then answers the end mark) —, then the endpoint stops, closing every workspace, and I stop the listener. toolListing answers the tool table, one definition a line (manytalk mcp --list-tools; H.5). Process-owned."
Class {
	#name : #McpStdio,
	#superclass : #IdentityObject,
	#instVars : [ 'endpoint', 'sourcesWriter', 'listener', 'url', 'host', 'pending', 'ended', 'profile' ],
	#category : 'Mcp-Server'
}

{ #category : #'instance creation' }
McpStdio class >> sourcesDir: aPathOrNil applicationPackages: someNamesOrNil webPort: aPortOrNil profile: aProfile host: somePairs [
	"As sourcesDir:applicationPackages:webPort:kept:token:profile:host:, the port not kept and the page's token a fresh one."
	^ self sourcesDir: aPathOrNil applicationPackages: someNamesOrNil webPort: aPortOrNil kept: false token: nil profile: aProfile host: somePairs
]

{ #category : #'instance creation' }
McpStdio class >> sourcesDir: aPathOrNil applicationPackages: someNamesOrNil webPort: aPortOrNil kept: aBoolean token: aTokenTextOrNil profile: aProfile host: somePairs [
	"As sourcesDir:applicationPackages:webPort:kept:token:host:, the endpoint's profile aProfile (#all, or #read for manytalk mcp --mcp-tools read: D.5's read-only profile, which over stdio is a profile, not a boundary; slice WS-MC3)."
	| answer |
	answer := self sourcesDir: aPathOrNil applicationPackages: someNamesOrNil webPort: aPortOrNil kept: aBoolean token: aTokenTextOrNil host: somePairs.
	(answer at: 1) profile: aProfile.
	^ answer
]

{ #category : #'instance creation' }
McpStdio class >> sourcesDir: aPathOrNil applicationPackages: someNamesOrNil webPort: aPortOrNil host: somePairs [
	"As sourcesDir:applicationPackages:webPort:kept:token:host:, the port not kept and the page's token a fresh one."
	^ self sourcesDir: aPathOrNil applicationPackages: someNamesOrNil webPort: aPortOrNil kept: false token: nil host: somePairs
]

{ #category : #'instance creation' }
McpStdio class >> sourcesDir: aPathOrNil applicationPackages: someNamesOrNil webPort: aPortOrNil kept: aBoolean token: aTokenTextOrNil host: somePairs [
	"The setup of manytalk mcp, in the process that then serves: the sources writer over aPathOrNil — the project's sources root, absolute as the host resolved it, confined to someNamesOrNil, the application's packages (ADR-035 B.4, B.5) —, with aPortOrNil the browser tools' listener on 127.0.0.1 (0 picks a free port) sharing that writer, the page's token aTokenTextOrNil (the host's, nil for a fresh one), aBoolean whether the port is one the host kept, which alone may give way to a free one (browserToolsOn:token:writer:fallBack:), and a carrier over them; somePairs are the host's words for image_info, { key. value } each. Answers { the carrier. the URL or nil. the listener's reference or nil }."
	| writer var server var reference carrier |
	SystemChangeNotifier applicationPackages: someNamesOrNil.
	writer := aPathOrNil isNil ifTrue: [ nil ] ifFalse: [ SourcesWriter spawnOn: aPathOrNil applicationPackages: someNamesOrNil ].
	server := nil.
	reference := nil.
	aPortOrNil isNil ifFalse: [
		server := self browserToolsOn: aPortOrNil token: aTokenTextOrNil writer: writer fallBack: aBoolean == true.
		reference := server spawnListener ].
	carrier := self basicNew
		setSourcesWriter: writer
		listener: reference
		url: (server isNil ifTrue: [ nil ] ifFalse: [ server url ])
		host: somePairs.
	^ { carrier. carrier url. reference }
]

{ #category : #'instance creation' }
McpStdio class >> browserToolsOn: aPort token: aTokenTextOrNil writer: aWriterOrNil fallBack: aBoolean [
	"The browser tools' server, started — bound on 127.0.0.1 at aPort, 0 picking a free port —, with the page's token aTokenTextOrNil, or a fresh one for nil, and the sources writer aWriterOrNil; a port that cannot be bound signals NetError. Since slice WS-MC5 the host keeps the port and the token across the image's restarts — a crash's, a hang's, a rewind's —, so that a tab opened before reconnects by itself to the new image (the page reconnects with the URL it has). Such a kept port (aBoolean) that cannot be bound again — another process took it meanwhile, and the tab's reconnection, its token among it, may reach that process — gives way to a free one under a fresh token, and the host opens the browser on the new URL; a port the command named, at the first start, never does (slice WS-MC5's review, S1): a script dialling it with the token of --token-file would hand a valid token to whoever holds it, so the start fails, as it always did."
	^ [ (self browserToolsServerOn: aPort token: aTokenTextOrNil writer: aWriterOrNil) start; yourself ]
		on: NetError
		do: [ :error |
			(aBoolean and: [ aPort ~= 0 ]) ifFalse: [ error pass ].
			error return: ((self browserToolsServerOn: 0 token: nil writer: aWriterOrNil) start; yourself) ]
]

{ #category : #'instance creation' }
McpStdio class >> browserToolsServerOn: aPort token: aTokenTextOrNil writer: aWriterOrNil [
	"The browser tools' server for aPort, not yet started (WebTools serverOn:assetsDir:), with the page's token aTokenTextOrNil or a fresh one, and the sources writer aWriterOrNil."
	| server |
	server := aTokenTextOrNil isNil
		ifTrue: [ WebTools serverOn: aPort assetsDir: nil ]
		ifFalse: [ (HttpServer on: aPort token: (SessionToken withText: aTokenTextOrNil)) assetsDir: nil; sessionClass: ToolSession; yourself ].
	server sourcesWriter: aWriterOrNil.
	^ server
]

{ #category : #listing }
McpStdio class >> toolListing [
	"The tool table as manytalk mcp --list-tools prints it (ADR-035 H.5): every tool's definition, as tools/list answers it under the profile #all, one JSON object a line, in the table's order."
	| out |
	out := StringBuilder new.
	(McpTools rowsFor: #all) do: [ :each |
		out nextPutAll: (Json render: (McpTools definitionOf: each)); lf ].
	^ out contents
]

{ #category : #initialization }
McpStdio >> setSourcesWriter: aWriterOrNil listener: aListenerOrNil url: aUrlOrNil host: somePairs [
	sourcesWriter := aWriterOrNil.
	listener := aListenerOrNil.
	url := aUrlOrNil.
	host := Dictionary new.
	somePairs do: [ :pair | host at: (pair at: 1) put: (pair at: 2) ].
	ended := false
]

{ #category : #accessing }
McpStdio >> profile: aProfile [
	"The endpoint's profile, #all (the default) or #read (D.5)."
	profile := aProfile
]

{ #category : #accessing }
McpStdio >> url [
	"The browser tools' URL with the page's token, or nil without a web port: the host writes it to --token-file and, with --open, hands it to the default browser once (slice WS-CC3), never to an output (D.3)."
	^ url
]

{ #category : #accessing }
McpStdio >> endpoint [
	^ endpoint
]

{ #category : #serving }
McpStdio >> serve [
	"Run the endpoint over the host's lines until the input ends, then stop it — every workspace closed, its evaluation cancelled — and the listener (C.3). The entry of manytalk mcp's serving process."
	endpoint := McpEndpoint on: self.
	endpoint host: host; sourcesWriter: sourcesWriter; listener: listener; profile: (profile ifNil: [ #all ]).
	"Marked served before the endpoint serves, so that a served image's tests skip the schedule scripts (ADR-035 E.3; slice WS-MC2): with --web-port the listener is set up through WebTools serverOn:, not through the serving entries that mark serve's image."
	TestCase beServed.
	[ endpoint serveInbox: self ] ensure: [ listener isNil ifFalse: [ listener send: #stop ] ].
	"A rewind_image's restart request, which the host reads as this process's answer (slice WS-RJ1; ADR-035 J.7): it recovers the files and serves a new image over the same channel. nil at an ordinary stop."
	^ endpoint restartRequest
]

{ #category : #inbox }
McpStdio >> isEmpty [
	"Whether no line waits now (the inbox protocol McpEndpoint >> serveFrom: reads); false once the input has ended, so that next answers the end mark. A line the host dropped for its length is answered here, a parse error, and the reading goes on (M1 of the slice's review)."
	ended ifTrue: [ ^ false ].
	[ pending isNil ifTrue: [ pending := SystemStdio readLine ].
	(pending isInteger and: [ pending > 0 ]) ] whileTrue: [
		endpoint refuseOversizeLine: pending.
		pending := nil ].
	^ pending isNil
]

{ #category : #inbox }
McpStdio >> looksEmpty [
	"isEmpty, which allocates nothing while no line waits (the endpoint's backstop, McpEndpoint >> probe:; slice WS-K89)."
	^ self isEmpty
]

{ #category : #inbox }
McpStdio >> watchPuts [
	"Nothing to register (the inbox protocol of McpEndpoint >> serveInbox:; slice WS-K89): the host signals the serving process itself whenever its line channel queues a line or the input ends (manytalk mcp's body, channel::Inbox::set_waker)."
	^ self
]

{ #category : #inbox }
McpStdio >> unwatchPuts [
	"Nothing to withdraw (watchPuts)."
	^ self
]

{ #category : #inbox }
McpStdio >> next [
	"The line isEmpty found, or the end mark (an Integer, no String) once the input has ended."
	| item |
	ended ifTrue: [ ^ SystemStdio endMark ].
	item := pending.
	pending := nil.
	(item isKindOf: String) ifTrue: [ ^ item ].
	ended := true.
	^ SystemStdio endMark
]

{ #category : #inbox }
McpStdio >> stopsAtOnce [
	"After the end of the input: whether a signal came too, or the client reads no more."
	^ SystemStdio stopsAtOnce
]

{ #category : #inbox }
McpStdio >> owes: anInteger [
	"The endpoint has taken so many lines that are not done yet: the host's time for the stop begins at none (SystemStdio class >> owes:)."
	SystemStdio owes: anInteger
]

{ #category : #carrying }
McpStdio >> send: aText exchange: anExchangeOrNil [
	"One message of the endpoint, a line of JSON without a line end, to standard output."
	SystemStdio writeLine: aText
]
