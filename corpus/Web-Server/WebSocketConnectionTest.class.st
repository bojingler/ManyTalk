"The opening handshake of RFC 6455 section 1.3 and the connection behaviour over a MemorySocket: message reassembly, pings, close frames, unmasked frames, sending and closing."
Class {
	#name : #WebSocketConnectionTest,
	#superclass : #TestCase,
	#category : 'Web-Server'
}

{ #category : #support }
WebSocketConnectionTest >> crlf [
	^ #[13 10] utf8Decoded
]

{ #category : #support }
WebSocketConnectionTest >> upgradeRequest [
	^ HttpRequest parseHead: ('GET /ws HTTP/1.1', self crlf, 'Host: 127.0.0.1', self crlf, 'Upgrade: websocket', self crlf, 'Connection: Upgrade', self crlf, 'Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==', self crlf, 'Sec-WebSocket-Version: 13') utf8Encoded
]

{ #category : #tests }
WebSocketConnectionTest >> testAcceptKeyOfRfc6455 [
	self assert: (WebSocketConnection acceptKeyFor: 'dGhlIHNhbXBsZSBub25jZQ==') equals: 's3pPLMBiTxaQ9kYGzzhZRbK+xOo='
]

{ #category : #tests }
WebSocketConnectionTest >> testHandshakeResponse [
	| text |
	text := (WebSocketConnection handshakeResponseFor: self upgradeRequest) asBytes utf8Decoded.
	self assert: (WebText does: text startWith: 'HTTP/1.1 101 Switching Protocols').
	self assert: (WebText indexOf: 'Upgrade: websocket' in: text) > 0.
	self assert: (WebText indexOf: 'Connection: Upgrade' in: text) > 0.
	self assert: (WebText indexOf: 'Sec-WebSocket-Accept: s3pPLMBiTxaQ9kYGzzhZRbK+xOo=' in: text) > 0.
	self assert: (WebText indexOf: 'Content-Length' in: text) equals: 0.
	self assert: (text copyFrom: text size - 3 to: text size) equals: #[13 10 13 10] utf8Decoded
]

{ #category : #tests }
WebSocketConnectionTest >> testUpgradeWritesTheHandshake [
	| socket connection |
	socket := MemorySocket on: #[].
	connection := WebSocketConnection upgrade: socket request: self upgradeRequest.
	self assert: connection isOpen.
	self assert: (WebText does: socket written utf8Decoded startWith: 'HTTP/1.1 101')
]

{ #category : #tests }
WebSocketConnectionTest >> testReceivesAMaskedTextMessage [
	| socket connection message |
	socket := MemorySocket on: #[129 133 55 250 33 61 127 159 77 81 88].
	connection := WebSocketConnection on: socket.
	message := connection receiveMessage.
	self assert: message isText.
	self assert: message isFinal.
	self assert: message text equals: 'Hello'.
	self assert: connection receiveMessage isNil.
	self deny: connection isOpen.
	self deny: socket isOpen
]

{ #category : #tests }
WebSocketConnectionTest >> testReassemblesFragmentsAndAnswersPings [
	| writer socket connection message |
	writer := ByteWriter new.
	writer nextPutAll: ((WebSocketFrame fin: false opcode: 1 payload: 'Hel' utf8Encoded) maskedWith: #[1 2 3 4]) encode.
	writer nextPutAll: ((WebSocketFrame ping: 'x' utf8Encoded) maskedWith: #[9 9 9 9]) encode.
	writer nextPutAll: ((WebSocketFrame fin: true opcode: 0 payload: 'lo' utf8Encoded) maskedWith: #[5 6 7 8]) encode.
	socket := MemorySocket on: writer contents.
	connection := WebSocketConnection on: socket.
	message := connection receiveMessage.
	self assert: message isText.
	self assert: message isFinal.
	self assert: message text equals: 'Hello'.
	self assert: socket written equals: #[138 1 120]
]

{ #category : #tests }
WebSocketConnectionTest >> testAnswersCloseFrames [
	| var socket var connection |
	socket := MemorySocket on: ((WebSocketFrame close: 1001 reason: 'going away') maskedWith: #[1 1 1 1]) encode.
	connection := WebSocketConnection on: socket.
	self assert: connection receiveMessage isNil.
	self deny: connection isOpen.
	self deny: socket isOpen.
	self assert: socket written equals: #[136 2 3 233].
	socket := MemorySocket on: (WebSocketFrame close maskedWith: #[1 1 1 1]) encode.
	connection := WebSocketConnection on: socket.
	self assert: connection receiveMessage isNil.
	self assert: socket written equals: #[136 0]
]

{ #category : #tests }
WebSocketConnectionTest >> testRejectsUnmaskedClientFrames [
	| socket connection written |
	socket := MemorySocket on: #[129 5 72 101 108 108 111].
	connection := WebSocketConnection on: socket.
	self assert: connection receiveMessage isNil.
	self deny: connection isOpen.
	written := socket written.
	self assert: (written at: 1) equals: 136.
	self assert: ((written at: 3) bitShift: 8) + (written at: 4) equals: 1002
]

{ #category : #tests }
WebSocketConnectionTest >> testRejectsContinuationWithoutAMessage [
	| socket connection written |
	socket := MemorySocket on: ((WebSocketFrame fin: true opcode: 0 payload: 'lo' utf8Encoded) maskedWith: #[5 6 7 8]) encode.
	connection := WebSocketConnection on: socket.
	self assert: connection receiveMessage isNil.
	written := socket written.
	self assert: ((written at: 3) bitShift: 8) + (written at: 4) equals: 1002
]

{ #category : #tests }
WebSocketConnectionTest >> testSendsUnmaskedFramesAndCloses [
	| socket connection |
	socket := MemorySocket on: #[].
	connection := WebSocketConnection on: socket.
	connection sendText: 'Hello'.
	self assert: socket written equals: #[129 5 72 101 108 108 111].
	connection sendBinary: #[1 2].
	self assert: (socket written copyFrom: 8 to: 11) equals: #[130 2 1 2].
	connection sendPing: #[].
	self assert: (socket written copyFrom: 12 to: 13) equals: #[137 0].
	connection close.
	self deny: connection isOpen.
	self deny: socket isOpen.
	self assert: (socket written copyFrom: 14 to: 17) equals: #[136 2 3 232].
	self assert: socket written size equals: 17.
	connection close.
	self assert: socket written size equals: 17.
	self should: [ connection sendText: 'late' ] raise: NetError
]

{ #category : #tests }
WebSocketConnectionTest >> testPollsTheSocketForInput [
	| socket connection |
	socket := MemorySocket on: #[129 5 72 101 108 108 111].
	connection := WebSocketConnection on: socket.
	self assert: (connection hasInput: 0).
	socket beSilent.
	self deny: (connection hasInput: 0).
	connection close.
	self assert: (connection hasInput: 0)
]
