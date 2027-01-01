"An HTTP/1.1 request (RFC 9112): method, request target, version, headers and body. parseHead: builds one from the bytes before the empty line; the server then adds the body named by Content-Length. Header names are kept lowercase; repeated headers are joined with a comma. The accessors the server needs are path, queryAt: and the WebSocket upgrade test of RFC 6455 section 4.2.1."
Class {
	#name : #HttpRequest,
	#superclass : #IdentityObject,
	#instVars : [ 'method', 'target', 'version', 'headers', 'body' ],
	#category : 'Web-Server'
}

{ #category : #parsing }
HttpRequest class >> parseHead: aByteArray [
	"A request from the request line and header lines (without the terminating empty line); an Error for anything malformed."
	| lines requestLine request |
	lines := WebText lines: aByteArray utf8Decoded.
	lines size = 0 ifTrue: [ ^ self error: 'empty request head' ].
	requestLine := WebText split: (lines at: 1) on: Character space.
	requestLine size = 3 ifFalse: [ ^ self error: 'malformed request line' ].
	(WebText does: (requestLine at: 3) startWith: 'HTTP/1.') ifFalse: [ ^ self error: 'unsupported protocol version' ].
	request := self basicNew setMethod: (requestLine at: 1) target: (requestLine at: 2) version: (requestLine at: 3).
	2 to: lines size do: [:index | request addHeaderLine: (lines at: index)].
	^ request
]

{ #category : #initialization }
HttpRequest >> setMethod: aMethod target: aTarget version: aVersion [
	method := aMethod.
	target := aTarget.
	version := aVersion.
	headers := Dictionary new.
	body := #[]
]

{ #category : #parsing }
HttpRequest >> addHeaderLine: aString [
	| colon name value |
	colon := WebText indexOf: $: in: aString startingAt: 1.
	colon <= 1 ifTrue: [ ^ self error: 'malformed header line' ].
	name := WebText lowercase: (WebText trim: (aString copyFrom: 1 to: colon - 1)).
	value := WebText trim: (aString copyFrom: colon + 1 to: aString size).
	(headers includesKey: name)
		ifTrue: [ headers at: name put: (headers at: name), ', ', value ]
		ifFalse: [ headers at: name put: value ]
]

{ #category : #accessing }
HttpRequest >> method [
	^ method
]

{ #category : #accessing }
HttpRequest >> target [
	^ target
]

{ #category : #accessing }
HttpRequest >> version [
	^ version
]

{ #category : #accessing }
HttpRequest >> body [
	^ body
]

{ #category : #accessing }
HttpRequest >> body: aByteArray [
	body := aByteArray
]

{ #category : #accessing }
HttpRequest >> headerAt: aName [
	"The value of the header, in any case, or nil."
	^ headers at: (WebText lowercase: aName) ifAbsent: [ nil ]
]

{ #category : #accessing }
HttpRequest >> headerNames [
	^ headers keys
]

{ #category : #accessing }
HttpRequest >> contentLength [
	"The declared body length, 0 without a Content-Length header; an Error for a malformed one."
	| value length |
	value := self headerAt: 'content-length'.
	value isNil ifTrue: [ ^ 0 ].
	length := WebText parseDecimal: value.
	length isNil ifTrue: [ ^ self error: 'malformed Content-Length' ].
	^ length
]

{ #category : #accessing }
HttpRequest >> path [
	"The request target before any query."
	| question |
	question := WebText indexOf: $? in: target startingAt: 1.
	question = 0 ifTrue: [ ^ target ].
	^ target copyFrom: 1 to: question - 1
]

{ #category : #accessing }
HttpRequest >> query [
	"The part of the target after the question mark, or an empty string."
	| question |
	question := WebText indexOf: $? in: target startingAt: 1.
	question = 0 ifTrue: [ ^ '' ].
	^ target copyFrom: question + 1 to: target size
]

{ #category : #accessing }
HttpRequest >> queryAt: aName [
	"The percent-decoded value of the first query parameter named aName, or nil."
	(WebText split: self query on: $&) do: [:pair | | equals |
		equals := WebText indexOf: $= in: pair startingAt: 1.
		equals = 0
			ifTrue: [ (WebText percentDecode: pair) = aName ifTrue: [ ^ '' ] ]
			ifFalse: [
				(WebText percentDecode: (pair copyFrom: 1 to: equals - 1)) = aName
					ifTrue: [ ^ WebText percentDecode: (pair copyFrom: equals + 1 to: pair size) ] ]].
	^ nil
]

{ #category : #testing }
HttpRequest >> isWebSocketUpgrade [
	"RFC 6455 section 4.2.1: a GET with Upgrade: websocket, Connection listing upgrade, a key and version 13."
	| upgrade |
	method = 'GET' ifFalse: [ ^ false ].
	upgrade := self headerAt: 'upgrade'.
	upgrade isNil ifTrue: [ ^ false ].
	(WebText lowercase: upgrade) = 'websocket' ifFalse: [ ^ false ].
	(WebText includesToken: 'upgrade' in: (self headerAt: 'connection')) ifFalse: [ ^ false ].
	self webSocketKey isNil ifTrue: [ ^ false ].
	^ (self headerAt: 'sec-websocket-version') = '13'
]

{ #category : #accessing }
HttpRequest >> webSocketKey [
	^ self headerAt: 'sec-websocket-key'
]
