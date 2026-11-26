"I am the behaviour of the Transcript service (ADR-014 §5; ADR-017 J): the actor that owns the system transcript. The global Transcript, a TranscriptStream, forwards what is written to it as one-way write: messages, so output is asynchronous and ordered per sender — my mailbox is FIFO in acceptance order (§15.3) — and each of my turns writes its piece to the hosting tool's device (the transcriptWrite primitive: the terminal for manytalk run, the transcript section of manytalk test, nothing for manytalk serve), keeps it in a bounded buffer of recent output (contents, at most bufferLimit characters beyond the latest piece) and offers it to my subscribers (ServiceSubscribers): actor references receive transcriptOutput: aString, the SharedQueues of the web tool sessions receive the piece when they have room — I never wait for a subscriber. flush is a request: its turn starts only after every message accepted before it, so it answers once all of them have been written (Transcript flush; the CLI drains me this way before it reads the device).

I am also the default reporter of actor failures (§15.4; ADR-017 open question 9): Actor spawn: gives every actor spawned without a reporter my reference, and actorFailure: writes one line per failed or discarded one-way message, in the format the runtime's own fallback uses — actor 'name': #selector failed: Tag: text.

TranscriptStream class >> initialize spawns me in the boot phase with a bounded mailbox that admits by waiting (mailboxCapacity, Companion §3.2), so a writer that outpaces the device waits for room instead of piling up accepted messages in the admission ledger; the build runs my init turn before it saves the image, which therefore carries me idle (ADR-017 H). My own failures cannot report to me: I have no reporter, and the runtime's fallback writes such a line to the device directly. I never write to Transcript myself (TranscriptStream writes to the device directly from my turns, since a write: from my own turn would queue behind it)."
Class {
	#name : #TranscriptService,
	#superclass : #IdentityObject,
	#instVars : [ 'recent', 'recentSize', 'subscribers', 'written' ],
	#category : 'System'
}

{ #category : #constants }
TranscriptService class >> mailboxCapacity [
	"How many accepted messages may wait for their turn before a writer waits for room (Companion §3.1–3.2)."
	^ 1024
]

{ #category : #constants }
TranscriptService class >> bufferLimit [
	"How many characters of recent output contents keeps (the latest piece is always kept whole)."
	^ 16384
]

{ #category : #constants }
TranscriptService class >> serviceProtocol [
	"The selectors my turns take (acceptsActorMessage:; ADR-017's amendment on an actor's protocol, slice WS-MV6): TranscriptStream's and the runtime's (actorFailure:, as every reporter), and the counts the tests ask. Every other is refused before it runs, whoever holds the reference (TranscriptStream service, classVarNamed: 'Service')."
	^ #(#write: #flush #contents #written #subscribe: #unsubscribe: #subscriberCount #droppedCount #actorFailure:)
]

{ #category : #'actor behaviour' }
TranscriptService >> acceptsActorMessage: aSelector [
	"A turn of my protocol alone (serviceProtocol; slice WS-MV6)."
	^ self class serviceProtocol includes: aSelector
]

{ #category : #initialization }
TranscriptService >> initialize [
	recent := OrderedCollection new.
	recentSize := 0.
	subscribers := ServiceSubscribers sending: #transcriptOutput:.
	written := 0
]

{ #category : #writing }
TranscriptService >> write: aString [
	"One piece of output (TranscriptStream >> nextPutAll:): the device, the buffer, the subscribers. A piece that is not text is ignored."
	| text |
	text := self textOf: aString.
	(text isNil or: [ text isEmpty ]) ifTrue: [ ^ self ].
	self primWrite: text.
	self remember: text.
	written := written + 1.
	subscribers publish: text
]

{ #category : #writing }
TranscriptService >> flush [
	"A request (Transcript flush): it runs after every message accepted before it, flushes the device and answers how many pieces have been written so far."
	self primFlush.
	^ written
]

{ #category : #accessing }
TranscriptService >> contents [
	"A request (Transcript contents): the recent output as one String."
	| out |
	out := StringBuilder new.
	recent do: [ :each | out nextPutAll: each ].
	^ out contents
]

{ #category : #accessing }
TranscriptService >> written [
	"A request: how many pieces have been written."
	^ written
]

{ #category : #subscribing }
TranscriptService >> subscribe: aSubscriber [
	"Offer every later piece to aSubscriber, an ActorReference or the SharedReference of a SharedQueue (ServiceSubscribers, which tells them by class since slice WS-MV6); anything else is ignored."
	(ServiceSubscribers isSubscriber: aSubscriber) ifFalse: [ ^ self ].
	subscribers add: aSubscriber
]

{ #category : #subscribing }
TranscriptService >> unsubscribe: aSubscriber [
	(ServiceSubscribers isSubscriber: aSubscriber) ifFalse: [ ^ self ].
	subscribers remove: aSubscriber
]

{ #category : #subscribing }
TranscriptService >> subscriberCount [
	"A request: how many subscribers there are."
	^ subscribers size
]

{ #category : #subscribing }
TranscriptService >> droppedCount [
	"A request: how many pieces a subscriber missed (a full queue or mailbox)."
	^ subscribers dropped
]

{ #category : #reporting }
TranscriptService >> actorFailure: anActorFailureReport [
	"The default reporter's message (§15.4; ADR-017 C.6): one line per failed or discarded one-way message — of a report the runtime made, told by its class (slice WS-MV6); anything else is ignored."
	(Behavior classOf: anActorFailureReport) == ActorFailureReport ifFalse: [ ^ self ].
	self write: (self lineFor: anActorFailureReport)
]

{ #category : #reporting }
TranscriptService >> lineFor: aReport [
	"actor 'name': #selector failed: Tag: text — the runtime's fallback format (ADR-017 A4.1)."
	| out name description |
	out := StringBuilder new.
	name := aReport actor isNil ifTrue: [ nil ] ifFalse: [ aReport actor name ].
	out nextPutAll: 'actor '.
	(self textOf: name) isNil
		ifTrue: [ out nextPutAll: '(unnamed)' ]
		ifFalse: [ out nextPut: $'; nextPutAll: (self textOf: name); nextPut: $' ].
	out nextPutAll: ': #'; nextPutAll: ((self textOf: aReport selector) ifNil: [ '?' ]).
	out space; nextPutAll: ((self textOf: aReport kind) ifNil: [ '?' ]).
	description := aReport description.
	description isNil ifFalse: [
		out nextPutAll: ': '; nextPutAll: ((self textOf: description tag) ifNil: [ '?' ]).
		(self textOf: description messageText) ifNotNil: [ :text | out nextPutAll: ': '; nextPutAll: text ] ].
	out lf.
	^ out contents
]

{ #category : #private }
TranscriptService >> textOf: anObject [
	"The text of a write: argument, or nil — a String or a Symbol, told by its class without a message to it (slice WS-MV6): an object of a program's own class ran its methods in my turn, and in every subscriber's process its piece reached."
	| class |
	class := Behavior classOf: anObject.
	(class == String or: [ class == Symbol ]) ifTrue: [ ^ SystemChange freshText: anObject ].
	^ nil
]

{ #category : #private }
TranscriptService >> remember: aString [
	"Keep aString in the bounded buffer of recent output."
	recent addLast: aString.
	recentSize := recentSize + aString size.
	[ recentSize > self class bufferLimit and: [ recent size > 1 ] ]
		whileTrue: [ recentSize := recentSize - recent removeFirst size ]
]

{ #category : #private }
TranscriptService >> primWrite: aString [
	"Hand aString to the hosting tool's transcript device. External effect (§30.1)."
	<primitive: #transcriptWrite>
	self primitiveFailed
]

{ #category : #private }
TranscriptService >> primFlush [
	"Make everything written to the device so far visible to the hosting tool."
	<primitive: #transcriptFlush>
	self primitiveFailed
]

{ #category : #printing }
TranscriptService >> printOn: aStream [
	aStream nextPutAll: 'a TranscriptService('; print: written; nextPutAll: ' written)'
]
