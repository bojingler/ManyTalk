"The per-launch secret that authenticates every browser connection (ADR-008, SECURITY.md): 128 bits of operating-system entropy as 32 lowercase hex digits. It is printed exactly once, by announceOn:port:, as the URL to open; printString never shows it; matches: compares every character so the time taken does not depend on where a wrong guess diverges."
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
	| mismatch |
	(anObject isKindOf: String) ifFalse: [ ^ false ].
	anObject size = text size ifFalse: [ ^ false ].
	mismatch := 0.
	1 to: text size do: [:index |
		mismatch := mismatch bitOr: ((text at: index) asInteger bitXor: (anObject at: index) asInteger)].
	^ mismatch = 0
]

{ #category : #announcing }
SessionToken >> announcement: aPort [
	"The one line that reveals the token: the URL to open."
	^ 'ManyTalk web tools: http://127.0.0.1:', aPort printString, '/#token=', text
]

{ #category : #announcing }
SessionToken >> announceOn: aTranscript port: aPort [
	aTranscript show: (self announcement: aPort); cr
]

{ #category : #printing }
SessionToken >> printOn: aStream [
	aStream nextPutAll: 'a SessionToken'
]
