"A WebSocket session for the HttpServer tests: each step receives one message, records its text and answers it prefixed with 'echo: '; the session is done when the connection closes. It shows the session protocol a ConnectionTask expects from the object the session class answers for a connection (HttpRequestHandler >> sessionClass:): run (serve until the connection ends), step (handle one message, false once done), transcriptQueue:control: (the transcript fan-out of ADR-011 H.5, which an echo session ignores) and close."
Class {
	#name : #EchoSession,
	#superclass : #Object,
	#instVars : [ 'connection', 'received' ],
	#category : 'Web-Server'
}

{ #category : #'instance creation' }
EchoSession class >> on: aWebSocketConnection [
	^ self basicNew setConnection: aWebSocketConnection
]

{ #category : #initialization }
EchoSession >> setConnection: aWebSocketConnection [
	connection := aWebSocketConnection.
	received := OrderedCollection new
]

{ #category : #accessing }
EchoSession >> received [
	"The texts received so far."
	^ received
]

{ #category : #running }
EchoSession >> run [
	"Serve until the connection ends: the loop a connection task runs."
	[ self step ] whileTrue
]

{ #category : #running }
EchoSession >> transcriptQueue: aSharedQueueOrNil control: aSharedReferenceOrNil [
	"An echo session shows no transcript: it never subscribes (control cell 2 stays nil), so the server never offers it a piece."
]

{ #category : #running }
EchoSession >> step [
	"Echo one message; false once the connection is done."
	| message |
	message := connection receiveMessage.
	message isNil ifTrue: [ ^ false ].
	received add: message text.
	connection sendText: 'echo: ', message text.
	^ true
]

{ #category : #lifecycle }
EchoSession >> close [
	connection close
]
