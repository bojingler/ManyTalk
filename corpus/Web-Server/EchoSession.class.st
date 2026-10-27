"A WebSocket session for the HttpServer tests: each step receives one message, records its text and answers it prefixed with 'echo: '; the session is done when the connection closes. It shows the session protocol a ConnectionTask expects from the object the session class answers for a connection (HttpRequestHandler >> sessionClass:): run (serve until the connection ends), step (handle one message, false once done), listener: (the listener actor's reference, which an echo session ignores), sourcesWriter: (the sources writer's reference, ignored too) and close."
Class {
	#name : #EchoSession,
	#superclass : #IdentityObject,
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
EchoSession >> listener: anActorReferenceOrNil [
	"An echo session never stops the server: the listener actor's reference is ignored."
]

{ #category : #running }
EchoSession >> sourcesWriter: aWriterReferenceOrNil [
	"An echo session edits no sources: the sources writer's reference is ignored."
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
