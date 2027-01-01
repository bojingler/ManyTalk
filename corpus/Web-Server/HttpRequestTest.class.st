"Request parsing, including the opening handshake of RFC 6455 section 1.3 and the query parameter that carries the session token."
Class {
	#name : #HttpRequestTest,
	#superclass : #TestCase,
	#category : 'Web-Server'
}

{ #category : #support }
HttpRequestTest >> crlf [
	^ #[13 10] utf8Decoded
]

{ #category : #support }
HttpRequestTest >> handshakeHead [
	"The client request of RFC 6455 section 1.3, without the empty line."
	^ ('GET /chat HTTP/1.1', self crlf,
		'Host: server.example.com', self crlf,
		'Upgrade: websocket', self crlf,
		'Connection: Upgrade', self crlf,
		'Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==', self crlf,
		'Origin: http://example.com', self crlf,
		'Sec-WebSocket-Protocol: chat, superchat', self crlf,
		'Sec-WebSocket-Version: 13') utf8Encoded
]

{ #category : #tests }
HttpRequestTest >> testParsesTheRequestLineAndHeaders [
	| request |
	request := HttpRequest parseHead: self handshakeHead.
	self assert: request method equals: 'GET'.
	self assert: request target equals: '/chat'.
	self assert: request path equals: '/chat'.
	self assert: request query equals: ''.
	self assert: request version equals: 'HTTP/1.1'.
	self assert: (request headerAt: 'host') equals: 'server.example.com'.
	self assert: (request headerAt: 'Sec-WebSocket-Key') equals: 'dGhlIHNhbXBsZSBub25jZQ=='.
	self assert: request webSocketKey equals: 'dGhlIHNhbXBsZSBub25jZQ=='.
	self assert: (request headerAt: 'missing') isNil.
	self assert: request contentLength equals: 0.
	self assert: request body equals: #[]
]

{ #category : #tests }
HttpRequestTest >> testRecognisesTheWebSocketUpgrade [
	| var request |
	request := HttpRequest parseHead: self handshakeHead.
	self assert: request isWebSocketUpgrade.
	request := HttpRequest parseHead: ('GET /ws HTTP/1.1', self crlf, 'Host: x', self crlf, 'Upgrade: websocket', self crlf, 'Connection: keep-alive, Upgrade', self crlf, 'Sec-WebSocket-Key: abc', self crlf, 'Sec-WebSocket-Version: 13') utf8Encoded.
	self assert: request isWebSocketUpgrade.
	request := HttpRequest parseHead: ('GET /ws HTTP/1.1', self crlf, 'Host: x') utf8Encoded.
	self deny: request isWebSocketUpgrade.
	request := HttpRequest parseHead: ('GET /ws HTTP/1.1', self crlf, 'Upgrade: websocket', self crlf, 'Connection: Upgrade', self crlf, 'Sec-WebSocket-Key: abc', self crlf, 'Sec-WebSocket-Version: 8') utf8Encoded.
	self deny: request isWebSocketUpgrade
]

{ #category : #tests }
HttpRequestTest >> testNamesIgnoreTheCaseOfAToZAlone [
	"HTTP's names and schemes are ASCII: no other letter is one of theirs, though asLowercase makes a k of the sign for Kelvin."
	| kelvin request response |
	kelvin := 'K'.
	self assert: 'k' equals: kelvin asLowercase.
	request := HttpRequest parseHead: ('GET /ws HTTP/1.1', self crlf, 'LINK: one', self crlf, 'LIN', kelvin, ': two', self crlf, 'Upgrade: WebSoc', kelvin, 'et', self crlf, 'Connection: Upgrade', self crlf, 'Sec-WebSocket-Key: abc', self crlf, 'Sec-WebSocket-Version: 13') utf8Encoded.
	self assert: (request headerAt: 'Link') equals: 'one'.
	self assert: (request headerAt: 'lin', kelvin) equals: 'two'.
	self deny: request isWebSocketUpgrade.
	response := HttpResponse status: 200 reason: 'OK'.
	response headerAt: 'Link' put: 'one'; headerAt: 'Lin', kelvin put: 'two'; headerAt: 'LINK' put: 'three'.
	self assert: (response headerAt: 'link') equals: 'three'.
	self deny: (WebText includesToken: 'link' in: 'lin', kelvin)
]

{ #category : #tests }
HttpRequestTest >> testQueryParameters [
	| var request |
	request := HttpRequest parseHead: 'GET /ws?token=abc%20d&x=1&flag HTTP/1.1' utf8Encoded.
	self assert: request path equals: '/ws'.
	self assert: request query equals: 'token=abc%20d&x=1&flag'.
	self assert: (request queryAt: 'token') equals: 'abc d'.
	self assert: (request queryAt: 'x') equals: '1'.
	self assert: (request queryAt: 'flag') equals: ''.
	self assert: (request queryAt: 'missing') isNil.
	request := HttpRequest parseHead: 'GET / HTTP/1.1' utf8Encoded.
	self assert: (request queryAt: 'token') isNil
]

{ #category : #tests }
HttpRequestTest >> testRepeatedHeadersAreJoinedAndLengthParsed [
	| request |
	request := HttpRequest parseHead: ('POST /x HTTP/1.1', self crlf, 'Accept: a', self crlf, 'accept: b', self crlf, 'Content-Length: 12') utf8Encoded.
	self assert: request method equals: 'POST'.
	self assert: (request headerAt: 'accept') equals: 'a, b'.
	self assert: request contentLength equals: 12.
	request body: #[1 2 3].
	self assert: request body equals: #[1 2 3]
]

{ #category : #tests }
HttpRequestTest >> testRejectsMalformedHeads [
	self should: [ HttpRequest parseHead: #[] ] raise: Error.
	self should: [ HttpRequest parseHead: 'GET /' utf8Encoded ] raise: Error.
	self should: [ HttpRequest parseHead: 'GET / FTP/1.0' utf8Encoded ] raise: Error.
	self should: [ HttpRequest parseHead: ('GET / HTTP/1.1', self crlf, 'no colon here') utf8Encoded ] raise: Error.
	self should: [ (HttpRequest parseHead: ('GET / HTTP/1.1', self crlf, 'Content-Length: ten') utf8Encoded) contentLength ] raise: Error
]
