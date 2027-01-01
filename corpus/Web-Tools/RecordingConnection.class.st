"A stand-in for WebSocketConnection in ToolSession tests: it hands out the queued incoming texts one by one as text frames, reports the connection closed when they run out, always has input waiting (hasInput:, the next text or the end), and records every text sent. Since slice WS-E9.0 a test of a durable session may keep it open (keepOpen): then it has input only while a text is queued, so the session serves its other work between two of the test's requests, and its end comes when the test ends the input (endInput) — the peer closing the socket, as a reload does."
Class {
	#name : #RecordingConnection,
	#superclass : #IdentityObject,
	#instVars : [ 'incoming', 'sent', 'open', 'held', 'parsed' ],
	#category : 'Web-Tools'
}

{ #category : #'instance creation' }
RecordingConnection class >> new [
	^ self basicNew initialize
]

{ #category : #initialization }
RecordingConnection >> initialize [
	incoming := OrderedCollection new.
	sent := OrderedCollection new.
	parsed := OrderedCollection new.
	open := true.
	held := false
]

{ #category : #queueing }
RecordingConnection >> queue: aString [
	incoming add: aString
]

{ #category : #queueing }
RecordingConnection >> keepOpen [
	"Stay open while no text is queued, until endInput: the connection of a page that waits."
	held := true
]

{ #category : #queueing }
RecordingConnection >> endInput [
	"The peer closes the connection once the queued texts are read."
	held := false
]

{ #category : #receiving }
RecordingConnection >> hasInput: milliseconds [
	"Input is always waiting — the next queued text, or the end of the connection — unless the connection is kept open and nothing is queued."
	^ (held and: [ open and: [ incoming isEmpty ] ]) not
]

{ #category : #receiving }
RecordingConnection >> receiveMessage [
	incoming isEmpty ifTrue: [
		open := false.
		^ nil ].
	^ WebSocketFrame text: incoming removeFirst
]

{ #category : #sending }
RecordingConnection >> sendText: aString [
	open ifFalse: [ ^ NetError signal: 'the WebSocket is closed' ].
	sent add: aString
]

{ #category : #accessing }
RecordingConnection >> sent [
	^ sent
]

{ #category : #accessing }
RecordingConnection >> sentObjects [
	"The sent texts parsed back into objects, each once: a test that serves a session until a reply is there asks for them after every slice."
	[ parsed size < sent size ] whileTrue: [ parsed add: (Json parse: (sent at: parsed size + 1)) ].
	^ parsed copy
]

{ #category : #accessing }
RecordingConnection >> forgetSent [
	"Begin anew with what is sent: a test that compares many cases one after the other looks at its own replies alone."
	sent := OrderedCollection new.
	parsed := OrderedCollection new
]

{ #category : #lifecycle }
RecordingConnection >> close [
	open := false
]

{ #category : #testing }
RecordingConnection >> isOpen [
	^ open
]
