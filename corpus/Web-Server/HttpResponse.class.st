"An HTTP/1.1 response: status, reason, ordered headers and a ByteArray body, serialised by asBytes. Every ordinary response carries the tool-page security headers of ADR-008 (Content-Security-Policy default-src self, no caching, nosniff, no referrer) and closes the connection; the 101 answer of a WebSocket handshake carries only the headers RFC 6455 requires. Since slice WS-MC3 (ADR-035 D.3) forbidden: names why a request is refused (the Host or Origin rule), unauthorized is the 401 of /mcp with WWW-Authenticate: Bearer, MCP's status for a missing or wrong MCP token, and eventStreamHeadFor: is the head of a Server-Sent Events reply (text/event-stream, X-Accel-Buffering: no, no length: the stream ends with the connection)."
Class {
	#name : #HttpResponse,
	#superclass : #IdentityObject,
	#instVars : [ 'status', 'reason', 'headerNames', 'headerValues', 'body' ],
	#category : 'Web-Server'
}

{ #category : #'instance creation' }
HttpResponse class >> status: aCode reason: aReason [
	^ self basicNew setStatus: aCode reason: aReason
]

{ #category : #'instance creation' }
HttpResponse class >> ok: aByteArray contentType: aContentType [
	"A 200 response with the given body and the security headers of tool pages."
	^ self status: 200 reason: 'OK' body: aByteArray contentType: aContentType
]

{ #category : #'instance creation' }
HttpResponse class >> status: aCode reason: aReason body: aByteArray contentType: aContentType [
	| response |
	response := self status: aCode reason: aReason.
	response headerAt: 'Content-Type' put: aContentType.
	response headerAt: 'Content-Security-Policy' put: self contentSecurityPolicy.
	response headerAt: 'Cache-Control' put: 'no-store'.
	response headerAt: 'X-Content-Type-Options' put: 'nosniff'.
	response headerAt: 'Referrer-Policy' put: 'no-referrer'.
	response body: aByteArray.
	^ response
]

{ #category : #'instance creation' }
HttpResponse class >> status: aCode reason: aReason text: aString [
	"A plain-text response, used for every error."
	^ self status: aCode reason: aReason body: aString utf8Encoded contentType: 'text/plain; charset=utf-8'
]

{ #category : #'instance creation' }
HttpResponse class >> badRequest: aString [
	^ self status: 400 reason: 'Bad Request' text: aString
]

{ #category : #'instance creation' }
HttpResponse class >> forbidden [
	^ self status: 403 reason: 'Forbidden' text: 'a valid session token is required'
]

{ #category : #'instance creation' }
HttpResponse class >> forbidden: aString [
	"A 403 naming why the request is refused (ADR-035 D.3: the Host rule on every route, the Origin rule on /ws and /mcp)."
	^ self status: 403 reason: 'Forbidden' text: aString
]

{ #category : #'instance creation' }
HttpResponse class >> redirectTo: aUrl [
	"A 307 to aUrl, which no browser keeps (Cache-Control: no-store), with the security headers; its text doesn't name the address, which may hold a token."
	^ (self status: 307 reason: 'Temporary Redirect' text: 'the page is at 127.0.0.1') headerAt: 'Location' put: aUrl; yourself
]

{ #category : #'instance creation' }
HttpResponse class >> unauthorized [
	"The 401 of /mcp (ADR-035 D.3): the MCP token, presented as Authorization: Bearer, is missing or wrong — the page's token there is a wrong token —, with WWW-Authenticate: Bearer, MCP's status, after which a client's headers helper reads the token's file again."
	^ (self status: 401 reason: 'Unauthorized' text: 'the MCP token is required, as Authorization: Bearer') headerAt: 'WWW-Authenticate' put: 'Bearer'; yourself
]

{ #category : #'instance creation' }
HttpResponse class >> methodNotAllowed: anAllowedList text: aString [
	"A 405 whose Allow header lists anAllowedList (/mcp: POST, DELETE)."
	^ (self status: 405 reason: 'Method Not Allowed' text: aString) headerAt: 'Allow' put: anAllowedList; yourself
]

{ #category : #'instance creation' }
HttpResponse class >> eventStreamHeadFor: someHeaderPairs [
	"The head of a Server-Sent Events reply (ADR-035 C.5; slice WS-MC3): 200, text/event-stream, no caching, X-Accel-Buffering: no — so that no proxy holds the events back —, nosniff, and the connection closed at the stream's end, which is the response's end (no Content-Length); someHeaderPairs add { name. value } each (Mcp-Session-Id)."
	| writer |
	writer := ByteWriter new.
	writer nextPutUtf8: 'HTTP/1.1 200 OK'; nextPut: 13; nextPut: 10.
	({ { 'Content-Type'. 'text/event-stream' }. { 'Cache-Control'. 'no-store' }. { 'X-Accel-Buffering'. 'no' }. { 'X-Content-Type-Options'. 'nosniff' }. { 'Connection'. 'close' } }, someHeaderPairs) do: [ :pair |
		writer nextPutUtf8: (pair at: 1); nextPutUtf8: ': '; nextPutUtf8: (pair at: 2); nextPut: 13; nextPut: 10 ].
	writer nextPut: 13; nextPut: 10.
	^ writer contents
]

{ #category : #'instance creation' }
HttpResponse class >> notFound [
	^ self status: 404 reason: 'Not Found' text: 'not found'
]

{ #category : #'instance creation' }
HttpResponse class >> methodNotAllowed [
	^ (self status: 405 reason: 'Method Not Allowed' text: 'only GET is served') headerAt: 'Allow' put: 'GET'; yourself
]

{ #category : #'instance creation' }
HttpResponse class >> internalError: aString [
	^ self status: 500 reason: 'Internal Server Error' text: aString
]

{ #category : #'instance creation' }
HttpResponse class >> switchingProtocols [
	^ self status: 101 reason: 'Switching Protocols'
]

{ #category : #accessing }
HttpResponse class >> contentSecurityPolicy [
	"default-src self as ADR-008 requires; the WebSocket to the same origin is spelled out for browsers whose self does not cover ws: yet."
	^ 'default-src ''self''; connect-src ''self'' ws://127.0.0.1:* ws://localhost:*; base-uri ''none''; object-src ''none''; frame-ancestors ''none'''
]

{ #category : #initialization }
HttpResponse >> setStatus: aCode reason: aReason [
	status := aCode.
	reason := aReason.
	headerNames := OrderedCollection new.
	headerValues := OrderedCollection new.
	body := #[]
]

{ #category : #accessing }
HttpResponse >> status [
	^ status
]

{ #category : #accessing }
HttpResponse >> reason [
	^ reason
]

{ #category : #accessing }
HttpResponse >> body [
	^ body
]

{ #category : #accessing }
HttpResponse >> body: aByteArray [
	body := aByteArray
]

{ #category : #accessing }
HttpResponse >> headerAt: aName put: aValue [
	"Sets the header, replacing an existing one of the same name in any case."
	1 to: headerNames size do: [:index |
		(WebText lowercase: (headerNames at: index)) = (WebText lowercase: aName) ifTrue: [
			headerValues at: index put: aValue.
			^ self ]].
	headerNames add: aName.
	headerValues add: aValue
]

{ #category : #accessing }
HttpResponse >> headerAt: aName [
	1 to: headerNames size do: [:index |
		(WebText lowercase: (headerNames at: index)) = (WebText lowercase: aName) ifTrue: [ ^ headerValues at: index ]].
	^ nil
]

{ #category : #converting }
HttpResponse >> asBytes [
	"The serialised response. Ordinary responses state their length and close the connection; the 101 answer does neither."
	| writer |
	status = 101 ifFalse: [
		self headerAt: 'Content-Length' put: body size printString.
		self headerAt: 'Connection' put: 'close' ].
	writer := ByteWriter new.
	writer nextPutUtf8: 'HTTP/1.1 ', status printString, ' ', reason.
	writer nextPut: 13; nextPut: 10.
	1 to: headerNames size do: [:index |
		writer nextPutUtf8: (headerNames at: index); nextPutUtf8: ': '; nextPutUtf8: (headerValues at: index).
		writer nextPut: 13; nextPut: 10].
	writer nextPut: 13; nextPut: 10.
	writer nextPutAll: body.
	^ writer contents
]
