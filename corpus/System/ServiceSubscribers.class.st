"I am the subscriber list of a system service actor (ADR-014 §5; ADR-017 J): TranscriptService and SystemChangeNotifier each own one, as part of their behaviour, so only the service's turns — one at a time, in acceptance order (§13.1, §15.3) — ever read or change me. A subscriber is never a block (blocks cannot cross a boundary, compatibility row 8b) but one of two shareable things:

- an ActorReference: publish: sends it the one-way message I was created with (sending: #transcriptOutput:, sending: #systemChanged:) with the published value as the argument. A subscriber whose actor is no longer accepting is dropped at the next publication (ActorUnavailable); one whose bounded mailbox rejects (MailboxFull) misses that value. A subscriber actor whose mailbox admits by waiting would make the service wait: give subscriber actors an unbounded or a rejecting mailbox.
- the SharedReference of a SharedQueue (SharedQueue >> reference): I build the producer facade over it (SharedQueue on:) and put each value on the queue when it has room; a full queue misses the value, because a service never waits for a subscriber. The service's turns are the queue's one producer — they run one at a time — and the subscriber is its one consumer (SharedQueue class comment).

A queue subscribed with addCounting: (since slice WS-MC1a: the MCP endpoint's feed of change records, ADR-035 J.9; since slice WS-MV1 also a browser tab's stream, which addCounting:replaying:missed: subscribes and replays in one turn, and told by addGap: of changes no record announced) counts what it misses, so that no value is lost silently: it keeps its last place for a gap mark, so that the value it has no room for is marked at once — an Integer, the count of the values it missed, in its place in the order —, and what it misses after that is put as a further mark before the next value it is offered, or at a flushGaps, as soon as it has room; its consumer reads a gap there rather than nothing.

add: and remove: take either kind; adding a subscriber twice keeps one entry, and anything else signals InvalidArgument. dropped counts the values a subscriber missed (full queue or mailbox, or a failed delivery), size the subscribers. Published values must be admissible for the subscribers (values, shared references, protocol objects): the services publish Strings and SystemChange values."
Class {
	#name : #ServiceSubscribers,
	#superclass : #IdentityObject,
	#instVars : [ 'selector', 'actors', 'queues', 'dropped', 'counting' ],
	#category : 'System'
}

{ #category : #'instance creation' }
ServiceSubscribers class >> sending: aSymbol [
	"A subscriber list whose actor subscribers receive aSymbol (a one-argument selector) with every published value."
	^ self basicNew setSelector: aSymbol
]

{ #category : #testing }
ServiceSubscribers class >> isSubscriber: anObject [
	"Whether anObject can subscribe: an ActorReference, or a read-write SharedReference large enough to carry a SharedQueue (one element cell and its two counters). Since slice WS-MV6 its class is told without a message to it (Behavior classOf:), so that an object of a program's own class runs nothing in a service's turn, which asks me of its requests' arguments."
	| class |
	class := Behavior classOf: anObject.
	class == ActorReference ifTrue: [ ^ true ].
	^ class == SharedReference and: [ anObject isReadWrite and: [ anObject size >= 3 ] ]
]

{ #category : #initialization }
ServiceSubscribers >> setSelector: aSymbol [
	selector := aSymbol.
	actors := OrderedCollection new.
	queues := OrderedCollection new.
	dropped := 0.
	counting := IdentityDictionary new
]

{ #category : #accessing }
ServiceSubscribers >> selector [
	"The one-way message actor subscribers receive."
	^ selector
]

{ #category : #accessing }
ServiceSubscribers >> size [
	"How many subscribers there are."
	^ actors size + queues size
]

{ #category : #accessing }
ServiceSubscribers >> dropped [
	"How many values a subscriber missed so far: a full queue or mailbox, or a delivery that failed."
	^ dropped
]

{ #category : #testing }
ServiceSubscribers >> isEmpty [
	^ self size = 0
]

{ #category : #testing }
ServiceSubscribers >> includes: aSubscriber [
	(actors includes: aSubscriber) ifTrue: [ ^ true ].
	^ queues anySatisfy: [ :each | each reference == aSubscriber ]
]

{ #category : #subscribing }
ServiceSubscribers >> add: aSubscriber [
	"Subscribe an ActorReference or the SharedReference of a SharedQueue; answers aSubscriber. A subscriber already listed stays listed once; anything else signals InvalidArgument and changes nothing."
	(self class isSubscriber: aSubscriber) ifFalse: [ ^ InvalidArgument signal: 'a subscriber is an ActorReference or the read-write SharedReference of a SharedQueue' ].
	(self includes: aSubscriber) ifTrue: [ ^ aSubscriber ].
	(Behavior classOf: aSubscriber) == ActorReference
		ifTrue: [ actors add: aSubscriber ]
		ifFalse: [ queues add: (SharedQueue on: aSubscriber) ].
	^ aSubscriber
]

{ #category : #subscribing }
ServiceSubscribers >> addCounting: aQueueReference [
	"Subscribe the SharedReference of a SharedQueue that counts what it misses and is told so by a gap mark, an Integer put on it before the next value it gets (the class comment; slice WS-MC1a). Answers aQueueReference."
	| queue |
	((self class isSubscriber: aQueueReference) and: [ (Behavior classOf: aQueueReference) ~~ ActorReference ])
		ifFalse: [ ^ InvalidArgument signal: 'a counting subscriber is the read-write SharedReference of a SharedQueue' ].
	(self includes: aQueueReference) ifTrue: [ ^ aQueueReference ].
	queue := SharedQueue on: aQueueReference.
	queues add: queue.
	counting at: queue put: 0.
	^ aQueueReference
]

{ #category : #publishing }
ServiceSubscribers >> flushGaps [
	"Put every counting queue's pending gap mark that it has room for (SystemChangeNotifier flush asks it, so that a gap is told even when no value follows)."
	counting keysDo: [ :each | self putGapOn: each ]
]

{ #category : #publishing }
ServiceSubscribers >> addGap: anInteger [
	"Tell every counting queue that anInteger values went unpublished — SystemChangeNotifier's backstop, changes no record announced (slice WS-MV1; ADR-035 K.2) —: added to its pending gap mark, put as soon as it has room."
	anInteger > 0 ifFalse: [ ^ self ].
	counting keys do: [ :each |
		counting at: each put: (counting at: each) + anInteger.
		self putGapOn: each ]
]

{ #category : #subscribing }
ServiceSubscribers >> addCounting: aQueueReference replaying: someValues missed: anInteger [
	"addCounting:, with someValues put on the queue first — after a gap mark of anInteger when it is positive —, what the queue cannot hold counted for its next mark: one turn subscribes and replays, so that nothing published meanwhile is lost or repeated (SystemChangeNotifier subscribeCountingGaps:since:; slice WS-MV1). Answers aQueueReference."
	| queue |
	(self includes: aQueueReference) ifTrue: [ self remove: aQueueReference ].
	self addCounting: aQueueReference.
	queue := queues detect: [ :each | each reference == aQueueReference ].
	counting at: queue put: (anInteger max: 0).
	self putGapOn: queue.
	someValues do: [ :each | self put: each on: queue ].
	^ aQueueReference
]

{ #category : #accessing }
ServiceSubscribers >> isCounting: aSubscriber [
	"Whether aSubscriber is a counting queue."
	^ counting keys anySatisfy: [ :each | each reference == aSubscriber ]
]

{ #category : #subscribing }
ServiceSubscribers >> remove: aSubscriber [
	"Withdraw aSubscriber; answers whether it was listed."
	| queue |
	(actors includes: aSubscriber) ifTrue: [
		actors remove: aSubscriber.
		^ true ].
	queue := queues detect: [ :each | each reference == aSubscriber ] ifNone: [ nil ].
	queue isNil ifTrue: [ ^ false ].
	queues remove: queue.
	counting removeKey: queue ifAbsent: [ nil ].
	^ true
]

{ #category : #publishing }
ServiceSubscribers >> publish: aValue [
	"Offer aValue to every subscriber without waiting (see the class comment); answers the receiver."
	actors copy do: [ :each | self send: aValue to: each ].
	queues do: [ :each | self put: aValue on: each ]
]

{ #category : #private }
ServiceSubscribers >> send: aValue to: anActorReference [
	"One-way delivery to an actor subscriber: a closed actor is dropped from the list, a full mailbox misses the value."
	[ anActorReference send: selector with: aValue ]
		on: ActorUnavailable
		do: [ :e |
			actors remove: anActorReference ifAbsent: [ nil ].
			e return: nil ]
		on: Error
		do: [ :e |
			dropped := dropped + 1.
			e return: nil ]
]

{ #category : #private }
ServiceSubscribers >> put: aValue on: aSharedQueue [
	"Producer side of a queue subscriber: put aValue when there is room, never wait; a counting queue gets its pending gap mark first, and counts the value when it misses it."
	| isCounting |
	isCounting := counting includesKey: aSharedQueue.
	isCounting ifTrue: [ self putGapOn: aSharedQueue ].
	(self hasRoomFor: aSharedQueue counting: isCounting) ifFalse: [
		self miss: aSharedQueue counting: isCounting.
		isCounting ifTrue: [ self putGapOn: aSharedQueue ].
		^ self ].
	[ aSharedQueue nextPut: aValue ]
		on: Error
		do: [ :e | e return: (self miss: aSharedQueue counting: isCounting) ]
]

{ #category : #private }
ServiceSubscribers >> hasRoomFor: aSharedQueue counting: aBoolean [
	"Whether a value fits: a counting queue keeps its last place for a gap mark (the review of slice WS-MV1, m1), so that a value it has no room for is marked at once, the mark in that place, not at the next value or flush; a queue of one place keeps none."
	aBoolean ifFalse: [ ^ aSharedQueue isFull not ].
	aSharedQueue capacity <= 1 ifTrue: [ ^ aSharedQueue isFull not ].
	^ aSharedQueue size < (aSharedQueue capacity - 1)
]

{ #category : #private }
ServiceSubscribers >> miss: aSharedQueue counting: aBoolean [
	"A value aSharedQueue missed: counted, and for a counting queue added to its pending gap."
	dropped := dropped + 1.
	aBoolean ifTrue: [ counting at: aSharedQueue put: (counting at: aSharedQueue) + 1 ]
]

{ #category : #private }
ServiceSubscribers >> putGapOn: aSharedQueue [
	"A counting queue's pending gap — how many values it missed since its last mark —, put on it as an Integer when it has one and there is room."
	| missed |
	missed := counting at: aSharedQueue ifAbsent: [ 0 ].
	(missed > 0 and: [ aSharedQueue isFull not ]) ifFalse: [ ^ self ].
	aSharedQueue nextPut: missed.
	counting at: aSharedQueue put: 0
]

{ #category : #printing }
ServiceSubscribers >> printOn: aStream [
	aStream nextPutAll: 'a ServiceSubscribers('; print: self size; nextPutAll: ' sending #'; nextPutAll: selector; nextPut: $)
]
