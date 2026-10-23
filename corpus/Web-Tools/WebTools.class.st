"The entry point of the browser tools: an HttpServer on 127.0.0.1 whose authenticated WebSocket connections each run a ToolSession in their own Task (ADR-011 H.5; HttpServer class comment), served by the listener actor of ADR-017 J. manytalk serve evaluates spawnListenerOn:assetsDir:, which binds the port in the evaluating process, spawns the listener actor and answers its reference with the URL; the CLI prints the URL once and sends the reference #stop for a clean stop (a stop line or the end of its standard input; ADR-008). serveOn: does the same from Smalltalk — from the workspace of a running server, for a second server on another port — and announces the URL on the Transcript instead. Several tabs are served concurrently; an evaluation that does not return blocks its own connection only."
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
	"Bind 127.0.0.1 at aPort (0 picks a free port) in the calling process — a port that cannot be bound signals NetError here — and spawn the listener actor serving it (ADR-017 J). Answers { the actor's reference. the URL with the session token }: what manytalk serve sends #stop to, and the one line it prints."
	| server reference |
	server := self serverOn: aPort assetsDir: aPathStringOrNil.
	server start.
	reference := server spawnListener.
	^ Array with: reference with: server url
]

{ #category : #serving }
WebTools class >> serveOn: aPort [
	"Serve the tools on 127.0.0.1 at aPort (0 picks a free port) from a new listener actor, announce the URL with the session token on the Transcript once, and answer the actor's reference — send it #stop to stop the server."
	| server reference |
	server := self serverOn: aPort.
	server start.
	server announceOn: Transcript.
	reference := server spawnListener.
	^ reference
]

{ #category : #serving }
WebTools class >> serve [
	^ self serveOn: self defaultPort
]
