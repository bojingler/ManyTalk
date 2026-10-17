"A WebSocket session for the HttpServer tests: each step receives one message, records its text and answers it prefixed with 'echo: '; the session is done when the connection closes. It shows the session protocol the server expects from the object its onWebSocket: block answers: step (handle one message, false once done) and close."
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
