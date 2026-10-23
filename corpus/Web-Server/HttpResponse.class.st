"An HTTP/1.1 response: status, reason, ordered headers and a ByteArray body, serialised by asBytes. Every ordinary response carries the tool-page security headers of ADR-008 (Content-Security-Policy default-src self, no caching, nosniff, no referrer) and closes the connection; the 101 answer of a WebSocket handshake carries only the headers RFC 6455 requires."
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
		(headerNames at: index) asLowercase = aName asLowercase ifTrue: [
			headerValues at: index put: aValue.
			^ self ]].
	headerNames add: aName.
	headerValues add: aValue
]

{ #category : #accessing }
HttpResponse >> headerAt: aName [
	1 to: headerNames size do: [:index |
		(headerNames at: index) asLowercase = aName asLowercase ifTrue: [ ^ headerValues at: index ]].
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
