"The entry point of the browser tools: an HttpServer on 127.0.0.1 whose authenticated WebSocket connections each run a ToolSession. manytalk serve creates the server with serverOn:assetsDir:, starts it, prints its url once and runs it; serveOn: does the same from Smalltalk (manytalk run --eval 'WebTools serve') and announces the URL on the Transcript instead. In M1 the server is one cooperative logical process (HttpServer class comment): several tabs can be open, but evaluations run one at a time and an evaluation that does not return blocks the server, until M2 gives every connection its own Task."
Class {
	#name : #WebTools,
	#superclass : #Object,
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
	server onWebSocket: [:connection | ToolSession on: connection].
	^ server
]

{ #category : #serving }
WebTools class >> serveOn: aPort [
	"Serve the tools on 127.0.0.1 at aPort (0 picks a free port) until stopped, announcing the URL with the session token on the Transcript once."
	| server |
	server := self serverOn: aPort.
	server start.
	server announceOn: Transcript.
	^ server run
]

{ #category : #serving }
WebTools class >> serve [
	^ self serveOn: self defaultPort
]
