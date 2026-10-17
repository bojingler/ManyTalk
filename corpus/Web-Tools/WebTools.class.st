"The entry point of the browser tools: an HttpServer on 127.0.0.1 whose authenticated WebSocket connections each run a ToolSession. serveOn: is what manytalk serve runs in M1: it prints the URL carrying the session token to the Transcript once and serves until the server is stopped. In M1 one connection is served at a time, so one browser tab is the supported configuration until M2 gives every connection its own Task."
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
	"A configured, not yet started server."
	| server |
	server := HttpServer on: aPort.
	server onWebSocket: [:connection | (ToolSession on: connection) run].
	^ server
]

{ #category : #serving }
WebTools class >> serveOn: aPort [
	"Serve the tools on 127.0.0.1 at aPort (0 picks a free port) until stopped."
	^ (self serverOn: aPort) run
]

{ #category : #serving }
WebTools class >> serve [
	^ self serveOn: self defaultPort
]
