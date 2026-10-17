"Response serialisation and the security headers every tool page carries."
Class {
	#name : #HttpResponseTest,
	#superclass : #TestCase,
	#category : 'Web-Server'
}

{ #category : #support }
HttpResponseTest >> assert: aString includes: aSubstring [
	self assert: (WebText indexOf: aSubstring in: aString) > 0
]

{ #category : #tests }
HttpResponseTest >> testSerialisesStatusHeadersAndBody [
	| text |
	text := (HttpResponse ok: 'hi' utf8Encoded contentType: 'text/plain; charset=utf-8') asBytes utf8Decoded.
	self assert: (WebText does: text startWith: 'HTTP/1.1 200 OK').
	self assert: text includes: 'Content-Type: text/plain; charset=utf-8'.
	self assert: text includes: 'Content-Length: 2'.
	self assert: text includes: 'Connection: close'.
	self assert: text includes: 'Content-Security-Policy: default-src ''self'''.
	self assert: text includes: 'Cache-Control: no-store'.
	self assert: text includes: 'X-Content-Type-Options: nosniff'.
	self assert: text includes: 'Referrer-Policy: no-referrer'.
	self assert: (text copyFrom: text size - 5 to: text size) equals: #[13 10 13 10] utf8Decoded, 'hi'
]

{ #category : #tests }
HttpResponseTest >> testErrorResponses [
	self assert: HttpResponse notFound status equals: 404.
	self assert: HttpResponse forbidden status equals: 403.
	self assert: (HttpResponse badRequest: 'x') status equals: 400.
	self assert: HttpResponse methodNotAllowed status equals: 405.
	self assert: (HttpResponse methodNotAllowed headerAt: 'allow') equals: 'GET'.
	self assert: (HttpResponse internalError: 'boom') status equals: 500.
	self assert: (HttpResponse internalError: 'boom') body equals: 'boom' utf8Encoded
]

{ #category : #tests }
HttpResponseTest >> testHeadersReplaceByNameInAnyCase [
	| response |
	response := HttpResponse status: 200 reason: 'OK'.
	response headerAt: 'X-Test' put: 'a'.
	response headerAt: 'x-test' put: 'b'.
	self assert: (response headerAt: 'X-TEST') equals: 'b'.
	self assert: (response headerAt: 'other') isNil
]

{ #category : #tests }
HttpResponseTest >> testSwitchingProtocolsHasNoLengthOrClose [
	| text |
	text := HttpResponse switchingProtocols asBytes utf8Decoded.
	self assert: (WebText does: text startWith: 'HTTP/1.1 101 Switching Protocols').
	self assert: (WebText indexOf: 'Content-Length' in: text) equals: 0.
	self assert: (WebText indexOf: 'Connection: close' in: text) equals: 0
]
