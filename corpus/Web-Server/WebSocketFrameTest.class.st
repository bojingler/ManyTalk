"The framing examples of RFC 6455 section 5.7 (unmasked and masked Hello, fragments, ping and pong, 256-byte and 64 KiB binary frames), close frames, and the protocol violations the decoder refuses."
Class {
	#name : #WebSocketFrameTest,
	#superclass : #TestCase,
	#category : 'Web-Server'
}

{ #category : #support }
WebSocketFrameTest >> bytesOfLength: count [
	| buffer |
	buffer := ByteBuffer new: count.
	1 to: count do: [:index | buffer at: index put: index \\ 256].
	^ buffer asByteArray
]

{ #category : #support }
WebSocketFrameTest >> decode: aByteArray [
	^ WebSocketFrame readFrom: (MemorySocket on: aByteArray) timeout: nil
]

{ #category : #tests }
WebSocketFrameTest >> testUnmaskedTextFrame [
	| bytes frame |
	bytes := #[129 5 72 101 108 108 111].
	self assert: (WebSocketFrame text: 'Hello') encode equals: bytes.
	frame := self decode: bytes.
	self assert: frame isText.
	self assert: frame isFinal.
	self deny: frame isMasked.
	self deny: frame isControl.
	self assert: frame text equals: 'Hello'
]

{ #category : #tests }
WebSocketFrameTest >> testMaskedTextFrame [
	| bytes frame |
	bytes := #[129 133 55 250 33 61 127 159 77 81 88].
	frame := self decode: bytes.
	self assert: frame isMasked.
	self assert: frame maskingKey equals: #[55 250 33 61].
	self assert: frame text equals: 'Hello'.
	self assert: ((WebSocketFrame text: 'Hello') maskedWith: #[55 250 33 61]) encode equals: bytes
]

{ #category : #tests }
WebSocketFrameTest >> testFragmentedFrames [
	| socket first second |
	socket := MemorySocket on: #[1 3 72 101 108 128 2 108 111].
	first := WebSocketFrame readFrom: socket timeout: nil.
	self assert: first isText.
	self deny: first isFinal.
	self assert: first text equals: 'Hel'.
	second := WebSocketFrame readFrom: socket timeout: nil.
	self assert: second isContinuation.
	self assert: second isFinal.
	self assert: second text equals: 'lo'.
	self assert: socket atEnd.
	self assert: (WebSocketFrame fin: false opcode: 1 payload: 'Hel' utf8Encoded) encode equals: #[1 3 72 101 108].
	self assert: (WebSocketFrame fin: true opcode: 0 payload: 'lo' utf8Encoded) encode equals: #[128 2 108 111]
]

{ #category : #tests }
WebSocketFrameTest >> testPingAndPong [
	| frame |
	self assert: (WebSocketFrame ping: 'Hello' utf8Encoded) encode equals: #[137 5 72 101 108 108 111].
	self assert: (WebSocketFrame pong: 'Hello' utf8Encoded) encode equals: #[138 5 72 101 108 108 111].
	frame := self decode: #[137 5 72 101 108 108 111].
	self assert: frame isPing.
	self assert: frame isControl.
	self assert: frame payload equals: 'Hello' utf8Encoded.
	self assert: (self decode: #[138 5 72 101 108 108 111]) isPong
]

{ #category : #tests }
WebSocketFrameTest >> testCloseFrames [
	| var frame |
	frame := WebSocketFrame close: 1000 reason: 'bye'.
	self assert: frame encode equals: #[136 5 3 232 98 121 101].
	frame := self decode: #[136 5 3 232 98 121 101].
	self assert: frame isClose.
	self assert: frame closeCode equals: 1000.
	self assert: frame closeReason equals: 'bye'.
	self assert: WebSocketFrame close encode equals: #[136 0].
	self assert: (self decode: #[136 0]) closeCode equals: 1005.
	self assert: (self decode: #[136 0]) closeReason equals: ''
]

{ #category : #tests }
WebSocketFrameTest >> testSixteenBitLength [
	| payload encoded frame |
	payload := self bytesOfLength: 256.
	encoded := (WebSocketFrame binary: payload) encode.
	self assert: encoded size equals: 260.
	self assert: (encoded copyFrom: 1 to: 4) equals: #[130 126 1 0].
	frame := self decode: encoded.
	self assert: frame isBinary.
	self assert: frame payload equals: payload
]

{ #category : #tests }
WebSocketFrameTest >> testSixteenBitLengthsAtTheBoundaries [
	"Every payload size around the 7-bit and 16-bit boundaries round-trips, masked and unmasked. A
	16-bit extended length of exactly 127 was once read as the marker of a 64-bit length, so a
	client's 127-byte message ended its connection with a WebSocketError (found by WS-E8.1)."
	#(125 126 127 128 255 256 65535) do: [ :count |
		| payload plain masked |
		payload := self bytesOfLength: count.
		plain := self decode: (WebSocketFrame binary: payload) encode.
		self assert: plain payload equals: payload.
		masked := self decode: ((WebSocketFrame binary: payload) maskedWith: #[10 20 30 40]) encode.
		self assert: masked payload equals: payload.
		self assert: masked maskingKey equals: #[10 20 30 40] ].
	self assert: ((WebSocketFrame binary: (self bytesOfLength: 127)) encode copyFrom: 1 to: 4) equals: #[130 126 0 127]
]

{ #category : #tests }
WebSocketFrameTest >> testSixtyFourBitLength [
	| payload encoded frame |
	payload := self bytesOfLength: 65536.
	encoded := (WebSocketFrame binary: payload) encode.
	self assert: encoded size equals: 65546.
	self assert: (encoded copyFrom: 1 to: 10) equals: #[130 127 0 0 0 0 0 1 0 0].
	frame := self decode: encoded.
	self assert: frame isBinary.
	self assert: frame payload equals: payload
]

{ #category : #tests }
WebSocketFrameTest >> testMaskedLongFrameRoundTrip [
	| payload encoded frame |
	payload := self bytesOfLength: 300.
	encoded := ((WebSocketFrame binary: payload) maskedWith: #[10 20 30 40]) encode.
	self assert: (encoded copyFrom: 1 to: 8) equals: #[130 254 1 44 10 20 30 40].
	self assert: encoded size equals: 308.
	frame := self decode: encoded.
	self assert: frame payload equals: payload.
	self assert: frame maskingKey equals: #[10 20 30 40]
]

{ #category : #tests }
WebSocketFrameTest >> testMaskingIsItsOwnInverse [
	| key masked |
	key := #[55 250 33 61].
	masked := WebSocketFrame mask: 'Hello' utf8Encoded with: key.
	self assert: masked equals: #[127 159 77 81 88].
	self assert: (WebSocketFrame mask: masked with: key) equals: 'Hello' utf8Encoded.
	self assert: (WebSocketFrame mask: #[] with: key) equals: #[]
]

{ #category : #tests }
WebSocketFrameTest >> testRejectsProtocolViolations [
	self should: [ self decode: #[241 0] ] raise: WebSocketError.
	self should: [ self decode: #[131 0] ] raise: WebSocketError.
	self should: [ self decode: #[139 0] ] raise: WebSocketError.
	self should: [ self decode: #[137 126 0 200] ] raise: WebSocketError.
	self should: [ self decode: #[9 0] ] raise: WebSocketError.
	self should: [ self decode: #[130 127 1 0 0 0 0 0 0 0] ] raise: WebSocketError.
	self should: [ self decode: #[130 127 0 0 0 0 1 0 0 1] ] raise: WebSocketError
]

{ #category : #tests }
WebSocketFrameTest >> testTruncatedFramesEndTheConnection [
	self should: [ self decode: #[129] ] raise: NetError.
	self should: [ self decode: #[129 5 72] ] raise: NetError.
	self should: [ self decode: #[129 133 55 250] ] raise: NetError
]

{ #category : #tests }
WebSocketFrameTest >> testFramesAreValuesThatCrossBoundariesAsData [
	"A frame is a reference-free value of four fields (spec §1.2, §1.7; ADR-021 F.7, slice C8.0):
	frames with the same fields are equal, identical in representation and hash alike; masking
	answers a new frame rather than mutating the receiver; a frame crosses a boundary as data,
	decoded in a child and answered from its future."
	| frame twin masked decoded |
	frame := WebSocketFrame text: 'Hello'.
	twin := WebSocketFrame fin: true opcode: 1 payload: 'Hello' utf8Encoded maskingKey: nil.
	masked := frame maskedWith: #[55 250 33 61].
	self assert: frame isValue.
	self assert: frame isCompleted.
	self assert: frame equals: twin.
	self assert: frame == twin.
	self assert: frame hash equals: twin hash.
	self deny: frame = masked.
	self deny: frame isMasked.
	self assert: masked isMasked.
	self assert: masked payload equals: frame payload.
	self assert: masked text equals: 'Hello'.
	self assert: (RuntimeDiagnostics isReferenceFree: frame).
	self assert: (RuntimeDiagnostics isReferenceFree: masked).
	decoded := [ WebSocketFrame readFrom: (MemorySocket on: masked encode) timeout: nil ] future value.
	self assert: decoded equals: masked.
	self assert: ([ frame text ] future value) equals: 'Hello'
]
