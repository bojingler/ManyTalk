"One frame of RFC 6455 section 5.2: the FIN bit, the opcode, the unmasked payload and, for frames that were or will be masked, the 4-byte masking key. readFrom:timeout: decodes a frame from anything that answers next:timeout: (a NetSocket or a MemorySocket); encode answers the frame bytes, masked when a key is present (clients mask, the server never does). 64-bit lengths are decoded, but a frame longer than maxPayloadSize is refused before its payload is read.

I am a value (spec §1.2, §1.7; ADR-021 F.7, slice C8.0) of four fields — fin (a Boolean), opcode (an Integer), payload (a ByteArray, unmasked) and maskingKey (a 4-byte ByteArray, or nil for an unmasked frame) — all of them values, so a completed frame is reference-free (ADR-016 §2) and crosses boundaries as data: a decoded frame may be answered from a future or handed to another task as it is. Two frames with the same fields are = and ==, and hash alike, answered from my descriptor (§1.7.4: no =, hash or new of my own). Construction follows §1.3 and §1.9: every frame comes from one factory, fin:opcode:payload:maskingKey:, which obtains construction storage with basicNew, sets the four fields with one setter and sends complete — the other instance-creation methods, readFrom:timeout: and maskedWith: (a new frame, not a mutation) go through it. The accessors, the testing methods and encode are ordinary methods over the completed fields."
Class {
	#name : #WebSocketFrame,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #fin, #opcode, #payload, #maskingKey ],
	#category : 'Web-Server'
}

{ #category : #constants }
WebSocketFrame class >> continuationOpcode [
	^ 0
]

{ #category : #constants }
WebSocketFrame class >> textOpcode [
	^ 1
]

{ #category : #constants }
WebSocketFrame class >> binaryOpcode [
	^ 2
]

{ #category : #constants }
WebSocketFrame class >> closeOpcode [
	^ 8
]

{ #category : #constants }
WebSocketFrame class >> pingOpcode [
	^ 9
]

{ #category : #constants }
WebSocketFrame class >> pongOpcode [
	^ 10
]

{ #category : #constants }
WebSocketFrame class >> maxPayloadSize [
	"The longest frame or assembled message the server accepts: 16 MiB."
	^ 16777216
]

{ #category : #'instance creation' }
WebSocketFrame class >> fin: aBoolean opcode: anInteger payload: aByteArray maskingKey: aKeyOrNil [
	"The one factory (§1.3): construction storage, the setter, then completion by the runtime; the completed frame is answered."
	^ self basicNew setFin: aBoolean opcode: anInteger payload: aByteArray maskingKey: aKeyOrNil; complete
]

{ #category : #'instance creation' }
WebSocketFrame class >> fin: aBoolean opcode: anInteger payload: aByteArray [
	"An unmasked frame."
	^ self fin: aBoolean opcode: anInteger payload: aByteArray maskingKey: nil
]

{ #category : #'instance creation' }
WebSocketFrame class >> text: aString [
	^ self fin: true opcode: self textOpcode payload: aString utf8Encoded
]

{ #category : #'instance creation' }
WebSocketFrame class >> binary: aByteArray [
	^ self fin: true opcode: self binaryOpcode payload: aByteArray
]

{ #category : #'instance creation' }
WebSocketFrame class >> ping: aByteArray [
	^ self fin: true opcode: self pingOpcode payload: aByteArray
]

{ #category : #'instance creation' }
WebSocketFrame class >> pong: aByteArray [
	^ self fin: true opcode: self pongOpcode payload: aByteArray
]

{ #category : #'instance creation' }
WebSocketFrame class >> close [
	"A close frame without a status code."
	^ self fin: true opcode: self closeOpcode payload: #[]
]

{ #category : #'instance creation' }
WebSocketFrame class >> close: aCode reason: aString [
	| writer |
	writer := ByteWriter new.
	writer nextPutUint16: aCode; nextPutUtf8: aString.
	^ self fin: true opcode: self closeOpcode payload: writer contents
]

{ #category : #decoding }
WebSocketFrame class >> readFrom: aSource timeout: milliseconds [
	"Decode one frame from aSource (anything answering next:timeout:), unmasking a masked payload. Protocol violations signal WebSocketError; a source that ends signals NetError."
	| header first second fin opcode masked var length key var payload |
	header := aSource next: 2 timeout: milliseconds.
	first := header at: 1.
	second := header at: 2.
	fin := (first bitAnd: 16r80) ~= 0.
	(first bitAnd: 16r70) = 0 ifFalse: [ ^ WebSocketError signal: 'reserved bits set in frame header' ].
	opcode := first bitAnd: 16r0F.
	((opcode > 2 and: [ opcode < 8 ]) or: [ opcode > 10 ]) ifTrue: [ ^ WebSocketError signal: 'reserved opcode ', opcode printString ].
	masked := (second bitAnd: 16r80) ~= 0.
	length := second bitAnd: 16r7F.
	length = 126 ifTrue: [ | extended |
		extended := aSource next: 2 timeout: milliseconds.
		length := ((extended at: 1) bitShift: 8) + (extended at: 2) ].
	"The 7-bit field decides which extended length follows (RFC 6455 section 5.2): a 16-bit length of
	exactly 127 is a length, not the marker of a 64-bit one."
	(second bitAnd: 16r7F) = 127 ifTrue: [ | extended |
		extended := aSource next: 8 timeout: milliseconds.
		(((extended at: 1) bitOr: (extended at: 2)) bitOr: ((extended at: 3) bitOr: (extended at: 4))) = 0
			ifFalse: [ ^ WebSocketError signal: 'frame longer than the server accepts' ].
		length := (((extended at: 5) bitShift: 24) bitOr: ((extended at: 6) bitShift: 16)) bitOr: (((extended at: 7) bitShift: 8) bitOr: (extended at: 8)) ].
	length > self maxPayloadSize ifTrue: [ ^ WebSocketError signal: 'frame longer than the server accepts' ].
	(opcode >= 8 and: [ length > 125 ]) ifTrue: [ ^ WebSocketError signal: 'control frame payload longer than 125 bytes' ].
	(opcode >= 8 and: [ fin not ]) ifTrue: [ ^ WebSocketError signal: 'fragmented control frame' ].
	key := masked ifTrue: [ aSource next: 4 timeout: milliseconds ] ifFalse: [ nil ].
	payload := length = 0 ifTrue: [ #[] ] ifFalse: [ aSource next: length timeout: milliseconds ].
	masked ifTrue: [ payload := self mask: payload with: key ].
	^ self fin: fin opcode: opcode payload: payload maskingKey: key
]

{ #category : #masking }
WebSocketFrame class >> mask: aByteArray with: aKey [
	"Each byte XORed with the key byte at its index modulo 4 (RFC 6455 section 5.3); masking and unmasking are the same operation."
	| writer |
	writer := ByteWriter new.
	1 to: aByteArray size do: [:index |
		writer nextPut: ((aByteArray at: index) bitXor: (aKey at: (index - 1) \\ 4 + 1))].
	^ writer contents
]

{ #category : #initialization }
WebSocketFrame >> setFin: aBoolean opcode: anInteger payload: aByteArray maskingKey: aKeyOrNil [
	"Initialise construction storage (§1.3); only the factory sends me, before complete."
	fin := aBoolean.
	opcode := anInteger.
	payload := aByteArray.
	maskingKey := aKeyOrNil
]

{ #category : #accessing }
WebSocketFrame >> opcode [
	^ opcode
]

{ #category : #accessing }
WebSocketFrame >> payload [
	"The payload, unmasked."
	^ payload
]

{ #category : #accessing }
WebSocketFrame >> maskingKey [
	^ maskingKey
]

{ #category : #accessing }
WebSocketFrame >> text [
	"The payload as a String (for text frames)."
	^ payload utf8Decoded
]

{ #category : #accessing }
WebSocketFrame >> closeCode [
	"The status code of a close frame, 1005 when it carries none (RFC 6455 section 7.1.5)."
	payload size >= 2 ifTrue: [ ^ ((payload at: 1) bitShift: 8) + (payload at: 2) ].
	^ 1005
]

{ #category : #accessing }
WebSocketFrame >> closeReason [
	payload size > 2 ifTrue: [ ^ (payload copyFrom: 3 to: payload size) utf8Decoded ].
	^ ''
]

{ #category : #testing }
WebSocketFrame >> isFinal [
	^ fin
]

{ #category : #testing }
WebSocketFrame >> isMasked [
	^ maskingKey notNil
]

{ #category : #testing }
WebSocketFrame >> isContinuation [
	^ opcode = 0
]

{ #category : #testing }
WebSocketFrame >> isText [
	^ opcode = 1
]

{ #category : #testing }
WebSocketFrame >> isBinary [
	^ opcode = 2
]

{ #category : #testing }
WebSocketFrame >> isControl [
	^ opcode >= 8
]

{ #category : #testing }
WebSocketFrame >> isClose [
	^ opcode = 8
]

{ #category : #testing }
WebSocketFrame >> isPing [
	^ opcode = 9
]

{ #category : #testing }
WebSocketFrame >> isPong [
	^ opcode = 10
]

{ #category : #converting }
WebSocketFrame >> maskedWith: aKey [
	"The frame with the same FIN bit, opcode and payload that encodes masked with the 4-byte key, as a client would send it: a new value, the receiver being immutable."
	^ self class fin: fin opcode: opcode payload: payload maskingKey: aKey
]

{ #category : #converting }
WebSocketFrame >> encode [
	"The frame bytes of RFC 6455 section 5.2, masked when a key is present."
	| writer var first maskBit length |
	writer := ByteWriter new.
	first := opcode.
	fin ifTrue: [ first := first bitOr: 16r80 ].
	writer nextPut: first.
	maskBit := maskingKey isNil ifTrue: [ 0 ] ifFalse: [ 16r80 ].
	length := payload size.
	length <= 125
		ifTrue: [ writer nextPut: (maskBit bitOr: length) ]
		ifFalse: [
			length <= 16rFFFF
				ifTrue: [ writer nextPut: (maskBit bitOr: 126); nextPutUint16: length ]
				ifFalse: [ writer nextPut: (maskBit bitOr: 127); nextPutUint64: length ] ].
	maskingKey isNil
		ifTrue: [ writer nextPutAll: payload ]
		ifFalse: [
			writer nextPutAll: maskingKey.
			writer nextPutAll: (self class mask: payload with: maskingKey) ].
	^ writer contents
]
