"A stand-in for WebSocketConnection in ToolSession tests: it hands out the queued incoming texts one by one as text frames, reports the connection closed when they run out, always has input waiting (hasInput:, the next text or the end), and records every text sent."
Class {
	#name : #RecordingConnection,
	#superclass : #IdentityObject,
	#instVars : [ 'incoming', 'sent', 'open' ],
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
	open := true
]

{ #category : #queueing }
RecordingConnection >> queue: aString [
	incoming add: aString
]

{ #category : #receiving }
RecordingConnection >> hasInput: milliseconds [
	"Input is always waiting: the next queued text, or the end of the connection."
	^ true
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
	"The sent texts parsed back into objects."
	^ sent collect: [:each | Json parse: each]
]

{ #category : #lifecycle }
RecordingConnection >> close [
	open := false
]

{ #category : #testing }
RecordingConnection >> isOpen [
	^ open
]
