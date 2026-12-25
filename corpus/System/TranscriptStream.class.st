"I am the class of the global Transcript, the text sink for diagnostics and program output. I
accept the character-sink protocol (nextPut:, nextPutAll:, show:, print:, <<, cr, tab, space),
and since milestone M3 I am the façade of the Transcript service (ADR-014 §5; ADR-017 J): the
actor TranscriptService owns the transcript, and its reference is Service, a class variable my
class-side initialize binds in the boot phase and the boot phase seals. Every nextPutAll: — so
every show:, cr, tab, print:, display:, << — is a one-way write: message to the service: output
is asynchronous, ordered per sender (§15.3), written to the hosting tool's device by the
service's turn (the terminal for manytalk run, the transcript section of manytalk test) and
offered to the service's subscribers (the browser sessions of manytalk serve). A writer that
outpaces the device waits for room in the service's bounded mailbox. Output before the service
exists — the early boot phase, a pre-boot image — and output from the service's own turns go
straight to the device (the transcriptWrite primitive).

flush is a request: it answers once everything sent to the service before it has been written,
which is what a test that reads the transcript after show: waits for (and what the CLI does
before it reads the device). contents answers the service's recent output (a bounded buffer).
subscribe: and unsubscribe: take an ActorReference, which receives transcriptOutput: aString for
every later piece, or the SharedReference of a SharedQueue, which receives the pieces while it
has room (ServiceSubscribers): one-way messages, ordered with the subscriber's own writes; follow
them with flush to know they are in effect.

Inside a transaction (ADR-019 H.4, open question 8 as the owner decided it; §30.3) the transcript
defers: nextPutAll: — and so every show:, cr, print:, << — and flush register their effect with
Transaction afterCommit: instead of performing it, so the output appears in order when the
transaction commits, in the committing process, and never when it aborts or for an attempt a
retry discards; the listeners run then too. That is also where the text of a Warning that no
handler inside the transaction accepts goes, its default action running inside (L.1). Every
other request of the service — contents, subscribe:, unsubscribe: — has no deferred form and is
refused inside a transaction before effect with TransactionEffectError (§16.6).

The listener registry (addListener:) stays for in-image listeners: it admits SafeCallables only
(it is shared storage, ADR-011 E.3) and invokes them synchronously in the writing process before
the text goes to the service. A facility of the system, I am my own deep copy (deepCopyInto:,
deepCopiesBySnapshot; D180)."
Class {
	#name : #TranscriptStream,
	#superclass : #IdentityObject,
	#instVars : [ 'listeners' ],
	#classVars : [ 'Service' ],
	#category : 'System'
}

{ #category : #'class initialization' }
TranscriptStream class >> initialize [
	"Boot phase (ADR-014 §1, §5; ADR-017 J): spawn the Transcript service and bind its reference,
	a constant the boot phase seals. Its mailbox is bounded and admits by waiting; its init turn
	runs when the build drains the boot phase, so the image carries it idle (ADR-017 H)."
	Service := (Actor spawn: TranscriptService with: (ActorSpec build: [ :spec |
		spec
			name: 'Transcript';
			capacity: TranscriptService mailboxCapacity;
			admission: #wait ])) reference
]

{ #category : #writing }
TranscriptStream class >> plainText: anObject [
	"anObject as the text a piece of output is: a String of its own when it is a String or a Symbol, told by its class without a message to it, else a String that says what it was (SystemChange class >> plainText:what:; slice WS-MV6, the audit's group 6): asString may answer any object, which went to the Transcript service and every tab's transcript queue, where size and do: ran its class's methods in their processes."
	^ SystemChange plainText: anObject what: 'the transcript text'
]

{ #category : #accessing }
TranscriptStream class >> service [
	"The ActorReference of the Transcript service, or nil before the boot phase spawned it."
	^ Service
]

{ #category : #initialization }
TranscriptStream >> initialize [
	listeners := OrderedCollection new
]

{ #category : #accessing }
TranscriptStream >> service [
	"The ActorReference of the Transcript service, or nil before the boot phase spawned it."
	^ Service
]

{ #category : #testing }
TranscriptStream >> isDirect [
	"Whether output goes straight to the device: before the service exists, and from the
	service's own turns (a write: from its own turn would queue behind that turn)."
	^ Service isNil or: [ Actor current == Service ]
]

{ #category : #writing }
TranscriptStream >> nextPutAll: aString [
	"Append aString (a String or Symbol) to the transcript: every listener is invoked
	synchronously with the String, then the text goes to the service as a one-way write: (or
	to the device, see isDirect). Inside a transaction all of it is deferred to the commit
	(ADR-019 H.4), and in the initialization rule of a write-once binding it is no effect of the
	rule's (§4.9.5): afterCommit: evaluates the block at once where no transaction runs. Answers
	the receiver."
	| text |
	text := self class plainText: aString asString.
	Transaction afterCommit: [ self deliver: text ]
]

{ #category : #private }
TranscriptStream >> deliver: aString [
	"Hand aString to the listeners, then to the service or the device (nextPutAll:)."
	listeners do: [ :each | each value: aString ].
	aString isEmpty ifTrue: [ ^ self ].
	self isDirect ifTrue: [ ^ self primWrite: aString ].
	Service send: #write: with: aString
]

{ #category : #writing }
TranscriptStream >> flush [
	"Answer once everything this process sent to the service before has been written to the
	device — a request the service answers after every message accepted before it (§15.3) —
	and make the device's output visible to the hosting tool. Inside a transaction, deferred to
	the commit with the writes it follows (ADR-019 H.4)."
	Transaction afterCommit: [
		self isDirect ifFalse: [ (Service request: #flush) value ].
		self primFlush ]
]

{ #category : #writing }
TranscriptStream >> endEntry [
	"Pharo's and VisualWorks' name for flush."
	^ self flush
]

{ #category : #accessing }
TranscriptStream >> contents [
	"The service's recent output (TranscriptService bufferLimit), including everything this
	process wrote before; empty before the service exists."
	self isDirect ifTrue: [ ^ '' ].
	^ (Service request: #contents) value
]

{ #category : #subscribing }
TranscriptStream >> subscribe: aSubscriber [
	"Offer every later piece of output to aSubscriber: an ActorReference (transcriptOutput: aString)
	or the read-write SharedReference of a SharedQueue (ServiceSubscribers). A one-way message;
	anything else signals InvalidArgument. Answers aSubscriber."
	(ServiceSubscribers isSubscriber: aSubscriber) ifFalse: [ ^ InvalidArgument signal: 'a transcript subscriber is an ActorReference or the SharedReference of a SharedQueue' ].
	Service isNil ifTrue: [ ^ aSubscriber ].
	Service send: #subscribe: with: aSubscriber.
	^ aSubscriber
]

{ #category : #subscribing }
TranscriptStream >> unsubscribe: aSubscriber [
	"Withdraw a subscription (a one-way message: safe in an ensure: block). Answers aSubscriber."
	Service isNil ifTrue: [ ^ aSubscriber ].
	Service send: #unsubscribe: with: aSubscriber.
	^ aSubscriber
]

{ #category : #listening }
TranscriptStream >> addListener: aListener [
	"Register an object answering value: that receives, synchronously and in the writing
	process, every String written to the transcript. I am a global, so my registry is shared
	storage: a listener must be admissible for repeated sharing (§4.9; ADR-011 E.3) — a
	SafeCallable or another protocol object, never an ordinary block, which is rejected with
	BoundaryViolation before the registry changes. Subscriptions to the service (subscribe:) are
	the asynchronous alternative. Answers the listener."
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
	"Hand aString to the hosting tool's transcript device. External effect."
	<primitive: #transcriptWrite>
	self primitiveFailed
]

{ #category : #private }
TranscriptStream >> primFlush [
	"Make everything written to the device so far visible to the hosting tool."
	<primitive: #transcriptFlush>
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

{ #category : #printing }
TranscriptStream >> printOn: aStream [
	aStream nextPutAll: 'Transcript'
]

{ #category : #copying }
TranscriptStream >> deepCopyInto: copies [
	"The global Transcript, a facility of the system whose identity is its meaning: my own deep copy
	(D180), as the protocol objects and the Kernel-Shared facilities are."
	^ self
]

{ #category : #copying }
TranscriptStream >> deepCopiesBySnapshot [
	"I am my own deep copy (deepCopyInto:), whoever may write me: deepCopy answers me as myself and
	never reads me (IdentityObject >> deepCopiesBySnapshot; D174 (3), D180)."
	^ false
]
