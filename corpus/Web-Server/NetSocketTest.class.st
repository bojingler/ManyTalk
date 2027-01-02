"The buffering of NetSocket without a network (the re-check of slice WS-MC3, m8): each chunk read is copied once behind the unconsumed bytes, which slide to the front of the buffer or move into one twice as large when the chunk does not fit, so that a read costs time in proportion to its length; heads and counts that span chunks, slides and growths come back whole. The sockets are on a handle mt-net never handed out, and the tests feed them their chunks (append:) and read only what is buffered, so nothing is read from the network."
Class {
	#name : #NetSocketTest,
	#superclass : #TestCase,
	#category : 'Web-Server'
}

{ #category : #support }
NetSocketTest >> socket [
	"A socket whose handle names no connection: a read from the network would fail, and the tests need none."
	^ NetSocket onHandle: 123456789
]

{ #category : #support }
NetSocketTest >> bytes: count from: start [
	"count bytes counting up from start, modulo 256."
	| buffer |
	buffer := ByteBuffer new: count.
	1 to: count do: [ :index | buffer at: index put: (start + index - 1) \\ 256 ].
	^ buffer asByteArray
]

{ #category : #tests }
NetSocketTest >> testCountsComeBackWholeAcrossChunks [
	| socket |
	socket := self socket.
	socket append: (self bytes: 3000 from: 0).
	socket append: (self bytes: 3000 from: 3000).
	self assert: (socket next: 1000 timeout: 0) equals: (self bytes: 1000 from: 0).
	self assert: (socket next: 4500 timeout: 0) equals: (self bytes: 4500 from: 1000).
	self assert: (socket next: 500 timeout: 0) equals: (self bytes: 500 from: 5500).
	self assert: (socket next: 0 timeout: 0) equals: #[]
]

{ #category : #tests }
NetSocketTest >> testUnconsumedBytesSlideToTheFront [
	"A buffer of 4096 bytes, 100 of them unconsumed at its end: a chunk of 1000 does not fit behind them, and the 1100 bytes take less than half of the buffer, so the 100 slide to its front."
	| socket |
	socket := self socket.
	socket append: (self bytes: 4000 from: 0).
	self assert: (socket next: 3900 timeout: 0) equals: (self bytes: 3900 from: 0).
	socket append: (self bytes: 1000 from: 4000).
	self assert: (socket next: 1100 timeout: 0) equals: (self bytes: 1100 from: 3900)
]

{ #category : #tests }
NetSocketTest >> testTheBufferDoublesWhenTheBytesDoNotFit [
	"3000 unconsumed bytes and a chunk of 3000 take more than half of the 4096 bytes: they move into a buffer of 8192, and later chunks into one of 16384."
	| socket |
	socket := self socket.
	socket append: (self bytes: 4000 from: 0).
	self assert: (socket next: 1000 timeout: 0) equals: (self bytes: 1000 from: 0).
	socket append: (self bytes: 3000 from: 4000).
	socket append: (self bytes: 4000 from: 7000).
	socket append: (self bytes: 4000 from: 11000).
	self assert: (socket next: 14000 timeout: 0) equals: (self bytes: 14000 from: 1000)
]

{ #category : #tests }
NetSocketTest >> testAHeadIsFoundAcrossChunks [
	"The head's terminator split over two chunks, a second head behind it, and an empty head: each comes back without its CR LF CR LF, and the bytes behind it stay buffered."
	| socket crlf var writer head |
	socket := self socket.
	crlf := #[13 10].
	writer := ByteWriter new.
	writer nextPutUtf8: 'GET / HTTP/1.1'; nextPutAll: crlf; nextPutUtf8: 'X-Pad: '.
	5000 timesRepeat: [ writer nextPut: 97 ].
	head := writer contents.
	writer nextPutAll: #[13 10 13].
	socket append: writer contents.
	writer := ByteWriter new.
	writer nextPutAll: #[10]; nextPutUtf8: 'GET /web/app.js HTTP/1.1'; nextPutAll: crlf; nextPutAll: crlf; nextPutAll: crlf; nextPutAll: crlf; nextPutAll: #[7 8].
	socket append: writer contents.
	self assert: (socket readUntilDoubleCrlf: 16384 timeout: 0) equals: head.
	self assert: (socket readUntilDoubleCrlf: 16384 timeout: 0) equals: 'GET /web/app.js HTTP/1.1' utf8Encoded.
	self assert: (socket readUntilDoubleCrlf: 16384 timeout: 0) equals: #[].
	self assert: (socket next: 2 timeout: 0) equals: #[7 8]
]

{ #category : #'tests - limits' }
NetSocketTest >> testTheLimitOnDescriptorsIsNeverReadInATransaction [
	"ADR-T01 F row H18: an Integer, or nil where the system has none, the same at each question; an input from outside, so that a transaction refuses it as it does a clock."
	| limit |
	limit := NetSocket descriptorLimit.
	self assert: (limit isNil or: [ limit isInteger and: [ limit > 2 ] ]).
	self assert: NetSocket descriptorLimit equals: limit.
	self should: [ Transaction atomic: [ NetSocket descriptorLimit ] ] raise: TransactionEffectError
]
