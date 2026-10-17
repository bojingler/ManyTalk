"One connection in an HttpServer's table: the socket, the monotonic time of acceptance (so that a peer that never sends its request is dropped after the head timeout instead of occupying the server), and, once the connection has been upgraded, the session that handles its WebSocket messages. close ends whichever the connection carries."
Class {
	#name : #ServerConnection,
	#superclass : #Object,
	#instVars : [ 'socket', 'acceptedAt', 'session' ],
	#category : 'Web-Server'
}

{ #category : #'instance creation' }
ServerConnection class >> on: aSocket at: milliseconds [
	"A connection over aSocket accepted at milliseconds on the monotonic clock."
	^ self basicNew setSocket: aSocket at: milliseconds
]

{ #category : #initialization }
ServerConnection >> setSocket: aSocket at: milliseconds [
	socket := aSocket.
	acceptedAt := milliseconds
]

{ #category : #accessing }
ServerConnection >> socket [
	^ socket
]

{ #category : #accessing }
ServerConnection >> acceptedAt [
	"Monotonic milliseconds at acceptance."
	^ acceptedAt
]

{ #category : #accessing }
ServerConnection >> session [
	"The session handling the upgraded connection, or nil while the request has not arrived."
	^ session
]

{ #category : #accessing }
ServerConnection >> session: aSession [
	session := aSession
]

{ #category : #testing }
ServerConnection >> hasSession [
	^ session notNil
]

{ #category : #testing }
ServerConnection >> isOverdueAt: nowMillis after: timeoutMillis [
	"Whether more than timeoutMillis have passed since acceptance at nowMillis."
	^ nowMillis - acceptedAt > timeoutMillis
]

{ #category : #lifecycle }
ServerConnection >> close [
	"End the session when there is one (which closes its connection), else close the socket."
	session isNil
		ifTrue: [ socket close ]
		ifFalse: [ session close ]
]
