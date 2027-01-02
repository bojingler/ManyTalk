"The per-launch secret that authenticates every browser connection (ADR-008, SECURITY.md): 128 bits of operating-system entropy as 32 lowercase hex digits. It appears in clear exactly once, in the URL that opens the tool page (urlForPort:, printed by manytalk serve or announced by announceOn:port:), where it is the token query parameter that the server checks on the page and on the WebSocket upgrade; printString never shows it; matches: compares every character so the time taken does not depend on where a wrong guess diverges.

I am a value (spec §1.2, §1.7; ADR-021 F.7, slice C8.0): one field, text, an immutable String compared by content, so two tokens with the same text are = and == and have the same hash, which the runtime answers from my descriptor (§1.7.4: I define no =, hash or new of my own). Construction follows §1.3 and §1.9: withText: obtains construction storage with basicNew, sets the field with setText: and sends complete; generate draws the entropy and calls it. matches: and printOn: are ordinary methods; being reference-free I cross boundaries as data, so a token travels into a connection task as a value (ConnectionTask builds its handler from the token text that crossed)."
Class {
	#name : #SessionToken,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #text ],
	#category : 'Web-Server'
}

{ #category : #'instance creation' }
SessionToken class >> generate [
	^ self withText: (Hex encode: (SystemEntropy bytes: 16))
]

{ #category : #'instance creation' }
SessionToken class >> withText: aString [
	"The completed token whose text is aString (§1.3: construction storage, the setter, then
	completion by the runtime)."
	^ self basicNew setText: aString; complete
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
	aTranscript show: (self announcement: aPort), String cr
]

{ #category : #printing }
SessionToken >> printOn: aStream [
	aStream nextPutAll: 'a SessionToken'
]
