"A server-side WebSocket of RFC 6455 over a NetSocket (or a MemorySocket in tests). The class side completes the opening handshake: Sec-WebSocket-Accept is the Base64 of the SHA-1 of the client key and the GUID (section 4.2.2). receiveMessage answers complete text or binary messages, reassembling fragments and answering pings on the way; the send methods write unmasked frames; close performs an orderly close. Protocol violations are answered with status 1002 and end the connection. receiveMessage is called once input is waiting (the session polls with hasInput: first, a short read that parks its process, ADR-011 B.3) and then waits at most frameTimeoutMillis for the rest of a frame, so a stalled peer cannot hold the connection. One connection is driven by one logical process: its connection Task (ADR-011 H.5)."
Class {
	#name : #WebSocketConnection,
	#superclass : #IdentityObject,
	#instVars : [ 'socket', 'open' ],
	#category : 'Web-Server'
}

{ #category : #constants }
WebSocketConnection class >> frameTimeoutMillis [
	"How long the rest of a frame may take to arrive once its first bytes have; a peer that stalls longer is treated as gone (NetError, which receiveMessage turns into the end of the connection)."
	^ 10000
]

{ #category : #constants }
WebSocketConnection class >> guid [
	"The fixed string of RFC 6455 section 1.3."
	^ '258EAFA5-E914-47DA-95CA-C5AB0DC85B11'
]

{ #category : #handshake }
WebSocketConnection class >> acceptKeyFor: aClientKey [
	"Sec-WebSocket-Accept for a Sec-WebSocket-Key."
	^ Base64 encode: (Sha1 digest: (aClientKey, self guid) utf8Encoded)
]

{ #category : #handshake }
WebSocketConnection class >> handshakeResponseFor: anHttpRequest [
	| response |
	response := HttpResponse switchingProtocols.
	response headerAt: 'Upgrade' put: 'websocket'.
	response headerAt: 'Connection' put: 'Upgrade'.
	response headerAt: 'Sec-WebSocket-Accept' put: (self acceptKeyFor: anHttpRequest webSocketKey).
	^ response
]

{ #category : #'instance creation' }
WebSocketConnection class >> upgrade: aSocket request: anHttpRequest [
	"Complete the handshake for a request that isWebSocketUpgrade and answer the open connection."
	aSocket write: (self handshakeResponseFor: anHttpRequest) asBytes.
	^ self on: aSocket
]

{ #category : #'instance creation' }
WebSocketConnection class >> on: aSocket [
	"A connection over a socket whose handshake is complete."
	^ self basicNew setSocket: aSocket
]

{ #category : #initialization }
WebSocketConnection >> setSocket: aSocket [
	socket := aSocket.
	open := true
]

{ #category : #testing }
WebSocketConnection >> isOpen [
	^ open
]

{ #category : #receiving }
WebSocketConnection >> hasInput: milliseconds [
	"Whether a message, or the end of the connection, is waiting on the socket, waiting at most milliseconds for it (a park of the calling process, ADR-011 B.3): what a session polls before receiveMessage so that it can serve its transcript queue between messages. A closed connection and a socket whose poll fails count as having input, so that the next receive discovers the end."
	open ifFalse: [ ^ true ].
	^ [ socket poll: milliseconds ] on: NetError do: [:ex | true ]
]

{ #category : #receiving }
WebSocketConnection >> receiveMessage [
	"The next complete text or binary message as a final WebSocketFrame, or nil once the connection is closed: by a close frame (which is answered), by the peer going away, or by a protocol violation (answered with status 1002)."
	open ifFalse: [ ^ nil ].
	^ [ [ self readMessage ]
		on: WebSocketError
		do: [:ex | self closeWith: 1002 reason: ex description. nil ] ]
		on: NetError
		do: [:ex | self finish. nil ]
]

{ #category : #private }
WebSocketConnection >> readMessage [
	| var messageOpcode var writer |
	messageOpcode := nil.
	writer := nil.
	[ true ] whileTrue: [ | frame |
		frame := WebSocketFrame readFrom: socket timeout: self class frameTimeoutMillis.
		frame isMasked ifFalse: [ ^ WebSocketError signal: 'client frame is not masked' ].
		frame isControl
			ifTrue: [ (self handleControl: frame) ifFalse: [ ^ nil ] ]
			ifFalse: [
				frame isContinuation
					ifTrue: [ messageOpcode isNil ifTrue: [ ^ WebSocketError signal: 'continuation frame without a message' ] ]
					ifFalse: [
						messageOpcode notNil ifTrue: [ ^ WebSocketError signal: 'new message while a fragmented message is incomplete' ].
						messageOpcode := frame opcode.
						writer := ByteWriter new ].
				writer nextPutAll: frame payload.
				writer size > WebSocketFrame maxPayloadSize ifTrue: [ ^ WebSocketError signal: 'message longer than the server accepts' ].
				frame isFinal ifTrue: [ ^ WebSocketFrame fin: true opcode: messageOpcode payload: writer contents ] ] ]
]

{ #category : #private }
WebSocketConnection >> handleControl: aFrame [
	"Answer pings, ignore pongs, complete a close; answer whether the connection is still open."
	aFrame isPing ifTrue: [
		self sendFrame: (WebSocketFrame pong: aFrame payload).
		^ true ].
	aFrame isPong ifTrue: [ ^ true ].
	aFrame isClose ifTrue: [
		[ self sendFrame: (aFrame payload size >= 2
			ifTrue: [ WebSocketFrame close: aFrame closeCode reason: '' ]
			ifFalse: [ WebSocketFrame close ]) ] on: NetError do: [:ex | nil ].
		self finish.
		^ false ].
	^ WebSocketError signal: 'unknown control frame'
]

{ #category : #sending }
WebSocketConnection >> sendText: aString [
	self sendFrame: (WebSocketFrame text: aString)
]

{ #category : #sending }
WebSocketConnection >> sendBinary: aByteArray [
	self sendFrame: (WebSocketFrame binary: aByteArray)
]

{ #category : #sending }
WebSocketConnection >> sendPing: aByteArray [
	self sendFrame: (WebSocketFrame ping: aByteArray)
]

{ #category : #sending }
WebSocketConnection >> sendFrame: aFrame [
	open ifFalse: [ ^ NetError signal: 'the WebSocket is closed' ].
	socket write: aFrame encode
]

{ #category : #lifecycle }
WebSocketConnection >> close [
	"An orderly close with status 1000."
	self closeWith: 1000 reason: ''
]

{ #category : #lifecycle }
WebSocketConnection >> closeWith: aCode reason: aString [
	"Send a close frame with the status, then release the socket without waiting for the peer's answer."
	open ifFalse: [ ^ self ].
	[ self sendFrame: (WebSocketFrame close: aCode reason: aString) ] on: NetError do: [:ex | nil ].
	self finish
]

{ #category : #private }
WebSocketConnection >> finish [
	open := false.
	socket shutdown.
	socket close
]
