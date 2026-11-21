"The entry point of the browser tools: an HttpServer on 127.0.0.1 whose authenticated WebSocket connections each run a ToolSession in their own Task (ADR-011 H.5; HttpServer class comment), served by the listener actor of ADR-017 J. manytalk serve evaluates spawnListenerOn:assetsDir:sourcesDir:, which binds the port in the evaluating process, spawns — with a sources directory (manytalk serve --sources-dir, ADR-021 D.6) — the SourcesWriter actor over it, then the listener actor, and answers the listener's reference with the URL; the CLI prints the URL once and sends the reference #stop for a clean stop (a stop line or the end of its standard input; ADR-008). serveOn: does the same from Smalltalk — from the workspace of a running server, for a second server on another port — and announces the URL on the Transcript instead. Several tabs are served concurrently; since slice WS-E9.0 (the administrator's decision D42) every tab's session is durable — a reload presenting its id reattaches to it — and two processes, a front process serving the socket and every tool and an evaluator actor running the evaluations (ToolSession, ToolEvaluator), so an evaluation that does not return holds up its own workspace and inspector only, and the Processes view cancels it. Under manytalk serve --project (ADR-035 B.4, B.5; slice WS-AP1) the CLI evaluates spawnListenerOn:assetsDir:sourcesDir:applicationPackages: with the project's sources root and the application's package names, which confine the sources writer, and through it every session's changes, to the application's packages. Both entries mark the image served once the port is bound (TestCase class >> beServed; ADR-035 E.3, slice WS-MC2): from then on runSchedule:during: skips, since a schedule script would steer every process of the image."
Class {
	#name : #WebTools,
	#superclass : #IdentityObject,
	#category : 'Web-Tools'
}

{ #category : #constants }
WebTools class >> defaultPort [
	^ 8765
]

{ #category : #serving }
WebTools class >> serverOn: aPort [
	"A configured, not yet started server serving the embedded assets."
	^ self serverOn: aPort assetsDir: nil
]

{ #category : #serving }
WebTools class >> serverOn: aPort assetsDir: aPathStringOrNil [
	"A configured, not yet started server; aPathStringOrNil names the directory whose files are served instead of the embedded assets (development), nil serves the embedded ones."
	| server |
	server := HttpServer on: aPort.
	server assetsDir: aPathStringOrNil.
	server sessionClass: ToolSession.
	^ server
]

{ #category : #serving }
WebTools class >> spawnListenerOn: aPort assetsDir: aPathStringOrNil [
	"As spawnListenerOn:assetsDir:sourcesDir: without a sources directory."
	^ self spawnListenerOn: aPort assetsDir: aPathStringOrNil sourcesDir: nil
]

{ #category : #serving }
WebTools class >> spawnListenerOn: aPort assetsDir: aPathStringOrNil sourcesDir: aSourcesPathOrNil [
	"Bind 127.0.0.1 at aPort (0 picks a free port) in the calling process — a port that cannot be bound signals NetError here — and spawn the listener actor serving it (ADR-017 J); with aSourcesPathOrNil — the directory manytalk serve --sources-dir granted, absolute as the host resolved it (ADR-021 D.6) — first the SourcesWriter actor over it, whose reference every connection task hands its session. Answers { the listener's reference. the URL with the session token }: what manytalk serve sends #stop to, and the one line it prints."
	^ self spawnListenerOn: aPort assetsDir: aPathStringOrNil sourcesDir: aSourcesPathOrNil applicationPackages: nil
]

{ #category : #serving }
WebTools class >> spawnListenerOn: aPort assetsDir: aPathStringOrNil sourcesDir: aSourcesPathOrNil applicationPackages: someNamesOrNil [
	"As spawnListenerOn:assetsDir:sourcesDir:, under manytalk serve --project (ADR-035 B.4, B.5; slice WS-AP1) with someNamesOrNil the application's package names — a literal Array of Symbols the host read from the project's sources root, which aSourcesPathOrNil is —: the sources writer is confined to them, and every session refuses before effect a change of what the kernel's root defines (ToolSession >> applicationPackages). nil confines nothing."
	^ self spawnListenerOn: aPort assetsDir: aPathStringOrNil sourcesDir: aSourcesPathOrNil applicationPackages: someNamesOrNil token: nil
]

{ #category : #serving }
WebTools class >> spawnListenerOn: aPort assetsDir: aPathStringOrNil sourcesDir: aSourcesPathOrNil applicationPackages: someNamesOrNil token: aTokenTextOrNil [
	"As spawnListenerOn:assetsDir:sourcesDir:applicationPackages:, the page's token aTokenTextOrNil the host made (manytalk serve, slice WS-MC3: the tokens are made apart from the image's body, so that a supervisor can hold them, ADR-035 J.9), or a fresh one for nil."
	| server reference |
	server := aTokenTextOrNil isNil
		ifTrue: [ self serverOn: aPort assetsDir: aPathStringOrNil ]
		ifFalse: [ (HttpServer on: aPort token: (SessionToken withText: aTokenTextOrNil)) assetsDir: aPathStringOrNil; sessionClass: ToolSession; yourself ].
	aSourcesPathOrNil isNil ifFalse: [ server sourcesWriter: (SourcesWriter spawnOn: aSourcesPathOrNil applicationPackages: someNamesOrNil) ].
	server start.
	TestCase beServed.
	reference := server spawnListener.
	^ Array with: reference with: server url
]

{ #category : #serving }
WebTools class >> serveOn: aPort [
	"Serve the tools on 127.0.0.1 at aPort (0 picks a free port) from a new listener actor, announce the URL with the session token on the Transcript once, and answer the actor's reference — send it #stop to stop the server."
	| server reference |
	server := self serverOn: aPort.
	server start.
	TestCase beServed.
	server announceOn: Transcript.
	reference := server spawnListener.
	^ reference
]

{ #category : #serving }
WebTools class >> serve [
	^ self serveOn: self defaultPort
]
