"The Base64 test vectors of RFC 4648 section 10, round trips, the WebSocket accept value of RFC 6455 section 1.3, and rejection of malformed text."
Class {
	#name : #Base64Test,
	#superclass : #TestCase,
	#category : 'Web-Server'
}

{ #category : #tests }
Base64Test >> testRfc4648Vectors [
	self assert: (Base64 encode: #[]) equals: ''.
	self assert: (Base64 encode: 'f' utf8Encoded) equals: 'Zg=='.
	self assert: (Base64 encode: 'fo' utf8Encoded) equals: 'Zm8='.
	self assert: (Base64 encode: 'foo' utf8Encoded) equals: 'Zm9v'.
	self assert: (Base64 encode: 'foob' utf8Encoded) equals: 'Zm9vYg=='.
	self assert: (Base64 encode: 'fooba' utf8Encoded) equals: 'Zm9vYmE='.
	self assert: (Base64 encode: 'foobar' utf8Encoded) equals: 'Zm9vYmFy'
]

{ #category : #tests }
Base64Test >> testDecodeVectors [
	self assert: (Base64 decode: '') equals: #[].
	self assert: (Base64 decode: 'Zg==') equals: 'f' utf8Encoded.
	self assert: (Base64 decode: 'Zm8=') equals: 'fo' utf8Encoded.
	self assert: (Base64 decode: 'Zm9v') equals: 'foo' utf8Encoded.
	self assert: (Base64 decode: 'Zm9vYg==') equals: 'foob' utf8Encoded.
	self assert: (Base64 decode: 'Zm9vYmE=') equals: 'fooba' utf8Encoded.
	self assert: (Base64 decode: 'Zm9vYmFy') equals: 'foobar' utf8Encoded
]

{ #category : #tests }
Base64Test >> testAllByteValuesRoundTrip [
	| buffer bytes |
	buffer := ByteBuffer new: 256.
	1 to: 256 do: [:index | buffer at: index put: index - 1].
	bytes := buffer asByteArray.
	self assert: (Base64 decode: (Base64 encode: bytes)) equals: bytes.
	self assert: (Base64 encode: bytes) size equals: 344
]

{ #category : #tests }
Base64Test >> testPlusAndSlashAreInTheAlphabet [
	self assert: (Base64 encode: #[251 255]) equals: '+/8='.
	self assert: (Base64 decode: '+/8=') equals: #[251 255]
]

{ #category : #tests }
Base64Test >> testWebSocketAcceptValue [
	self assert: (Base64 encode: #[179 122 79 44 192 98 79 22 144 246 70 6 207 56 89 69 178 190 196 234]) equals: 's3pPLMBiTxaQ9kYGzzhZRbK+xOo='
]

{ #category : #tests }
Base64Test >> testMalformedTextIsRejected [
	self should: [ Base64 decode: 'Zg=' ] raise: Error.
	self should: [ Base64 decode: 'Zg==Zg==' ] raise: Error.
	self should: [ Base64 decode: 'Z=g=' ] raise: Error.
	self should: [ Base64 decode: 'Zm9v!g==' ] raise: Error.
	self should: [ Base64 decode: 'Zm9 ' ] raise: Error
]

{ #category : #tests }
Base64Test >> testTextIsNoBytes [
	| textOf |
	textOf := [ :block | block on: InvalidArgument do: [ :e | e return: e messageText ] ].
	self assert: 'Base64 encode: takes bytes, not a String: send it utf8Encoded first' equals: (textOf value: [ Base64 encode: 'hi' ]).
	self assert: 'Base64 encode: takes bytes, not a String: send it utf8Encoded first' equals: (textOf value: [ Base64 encode: '' ]).
	self assert: 'Hex encode: takes bytes, not a String: send it utf8Encoded first' equals: (textOf value: [ Hex encode: 'hi' ]).
	self assert: '6869' equals: (Hex encode: 'hi' utf8Encoded)
]
