"I am the class of the global Transcript, the text sink for diagnostics and program output. I
accept the character-sink protocol (nextPut:, nextPutAll:, show:, print:, <<, cr, tab, space);
each nextPutAll: hands its String to the transcriptWrite primitive, an external effect (spec
§30.1) that the hosting tool displays: the terminal for manytalk run, the browser transcript for
manytalk serve. Writing inside a transaction requires a transaction-compatible interface
(§6.7); the baseline rejects it with TransactionEffectError."
Class {
	#name : #TranscriptStream,
	#superclass : #IdentityObject,
	#instVars : [ 'listeners' ],
	#category : 'System'
}

{ #category : #initialization }
TranscriptStream >> initialize [
	listeners := OrderedCollection new
]

{ #category : #writing }
TranscriptStream >> nextPutAll: aString [
	"Append aString (a String or Symbol) to the transcript: every listener is invoked
	synchronously with the String, then the primitive sink receives it."
	| text |
	text := aString asString.
	listeners do: [ :each | each value: text ].
	self primWrite: text
]

{ #category : #listening }
TranscriptStream >> addListener: aListener [
	"Register an object answering value: that receives, synchronously and in the writing
	process, every String written to the transcript. I am a global, so my registry is shared
	storage: a listener must be admissible for repeated sharing (§4.9; ADR-011 E.3) — a
	SafeCallable or another protocol object, never an ordinary block, which is rejected with
	BoundaryViolation before the registry changes. The web tools' fan-out moves to
	transcriptTake and per-session SharedQueues (ADR-011 H.5). Answers the listener."
	(aListener boundaryAssessmentFor: #shared mode: #repeatedSharing) == #admissible
		ifFalse: [ ^ BoundaryViolation signal: 'a transcript listener must be admissible for repeated sharing: a SafeCallable, not a block' ].
	listeners add: aListener.
	^ aListener
]

{ #category : #listening }
TranscriptStream >> removeListener: aOneArgumentBlock [
	^ listeners remove: aOneArgumentBlock ifAbsent: [ nil ]
]

{ #category : #private }
TranscriptStream >> primWrite: aString [
	"Hand aString to the hosting tool's transcript sink. External effect."
	<primitive: #transcriptWrite>
	self primitiveFailed
]

{ #category : #writing }
TranscriptStream >> nextPut: aCharacter [
	self nextPutAll: aCharacter asString
]

{ #category : #writing }
TranscriptStream >> show: anObject [
	self nextPutAll: anObject displayString
]

{ #category : #writing }
TranscriptStream >> print: anObject [
	self nextPutAll: anObject printString
]

{ #category : #writing }
TranscriptStream >> display: anObject [
	self nextPutAll: anObject displayString
]

{ #category : #writing }
TranscriptStream >> << anObject [
	self nextPutAll: anObject displayString
]

{ #category : #writing }
TranscriptStream >> cr [
	self nextPutAll: String cr
]

{ #category : #writing }
TranscriptStream >> tab [
	self nextPutAll: String tab
]

{ #category : #writing }
TranscriptStream >> space [
	self nextPutAll: String space
]

{ #category : #writing }
TranscriptStream >> flush [
	"Make everything written so far visible to the hosting tool."
	<primitive: #transcriptFlush>
	self primitiveFailed
]

{ #category : #printing }
TranscriptStream >> printOn: aStream [
	aStream nextPutAll: 'Transcript'
]
