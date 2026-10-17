"The per-launch secret that authenticates every browser connection (ADR-008, SECURITY.md): 128 bits of operating-system entropy as 32 lowercase hex digits. It appears in clear exactly once, in the URL that opens the tool page (urlForPort:, printed by manytalk serve or announced by announceOn:port:), where it is the token query parameter that the server checks on the page and on the WebSocket upgrade; printString never shows it; matches: compares every character so the time taken does not depend on where a wrong guess diverges."
Class {
	#name : #SessionToken,
	#superclass : #Object,
	#instVars : [ 'text' ],
	#category : 'Web-Server'
}

{ #category : #'instance creation' }
SessionToken class >> generate [
	^ self withText: (Hex encode: (SystemEntropy bytes: 16))
]

{ #category : #'instance creation' }
SessionToken class >> withText: aString [
	^ self basicNew setText: aString
]

{ #category : #initialization }
SessionToken >> setText: aString [
	text := aString
]

{ #category : #accessing }
SessionToken >> text [
	^ text
]

{ #category : #testing }
SessionToken >> matches: anObject [
	"Whether anObject is the token text."
	| var mismatch |
	(anObject isKindOf: String) ifFalse: [ ^ false ].
	anObject size = text size ifFalse: [ ^ false ].
	mismatch := 0.
	1 to: text size do: [:index |
		mismatch := mismatch bitOr: ((text at: index) asInteger bitXor: (anObject at: index) asInteger)].
	^ mismatch = 0
]

{ #category : #announcing }
SessionToken >> urlForPort: aPort [
	"The URL that opens the tool page on 127.0.0.1 at aPort with the token as its query parameter."
	^ 'http://127.0.0.1:', aPort printString, '/?token=', text
]

{ #category : #announcing }
SessionToken >> announcement: aPort [
	"The one line that reveals the token: the URL to open."
	^ 'ManyTalk web tools: ', (self urlForPort: aPort)
]

{ #category : #announcing }
SessionToken >> announceOn: aTranscript port: aPort [
	aTranscript show: (self announcement: aPort); cr
]

{ #category : #printing }
SessionToken >> printOn: aStream [
	aStream nextPutAll: 'a SessionToken'
]
