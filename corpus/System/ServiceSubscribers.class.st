"I am the subscriber list of a system service actor (ADR-014 §5; ADR-017 J): TranscriptService and SystemChangeNotifier each own one, as part of their behaviour, so only the service's turns — one at a time, in acceptance order (§13.1, §15.3) — ever read or change me. A subscriber is never a block (blocks cannot cross a boundary, compatibility row 8b) but one of two shareable things:

- an ActorReference: publish: sends it the one-way message I was created with (sending: #transcriptOutput:, sending: #systemChanged:) with the published value as the argument. A subscriber whose actor is no longer accepting is dropped at the next publication (ActorUnavailable); one whose bounded mailbox rejects (MailboxFull) misses that value. A subscriber actor whose mailbox admits by waiting would make the service wait: give subscriber actors an unbounded or a rejecting mailbox.
- the SharedReference of a SharedQueue (SharedQueue >> reference): I build the producer facade over it (SharedQueue on:) and put each value on the queue when it has room; a full queue misses the value, because a service never waits for a subscriber. The service's turns are the queue's one producer — they run one at a time — and the subscriber is its one consumer (SharedQueue class comment).

add: and remove: take either kind; adding a subscriber twice keeps one entry, and anything else signals InvalidArgument. dropped counts the values a subscriber missed (full queue or mailbox, or a failed delivery), size the subscribers. Published values must be admissible for the subscribers (values, shared references, protocol objects): the services publish Strings and SystemChange values."
Class {
	#name : #ServiceSubscribers,
	#superclass : #IdentityObject,
	#instVars : [ 'selector', 'actors', 'queues', 'dropped' ],
	#category : 'System'
}

{ #category : #'instance creation' }
ServiceSubscribers class >> sending: aSymbol [
	"A subscriber list whose actor subscribers receive aSymbol (a one-argument selector) with every published value."
	^ self basicNew setSelector: aSymbol
]

{ #category : #testing }
ServiceSubscribers class >> isSubscriber: anObject [
	"Whether anObject can subscribe: an ActorReference, or a read-write SharedReference large enough to carry a SharedQueue (one element cell and its two counters)."
	(anObject isKindOf: ActorReference) ifTrue: [ ^ true ].
	^ (anObject isKindOf: SharedReference) and: [ anObject isReadWrite and: [ anObject size >= 3 ] ]
]

{ #category : #initialization }
ServiceSubscribers >> setSelector: aSymbol [
	selector := aSymbol.
	actors := OrderedCollection new.
	queues := OrderedCollection new.
	dropped := 0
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
	(aSubscriber isKindOf: ActorReference)
		ifTrue: [ actors add: aSubscriber ]
		ifFalse: [ queues add: (SharedQueue on: aSubscriber) ].
	^ aSubscriber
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
	"Producer side of a queue subscriber: put aValue when there is room, never wait."
	aSharedQueue isFull ifTrue: [
		dropped := dropped + 1.
		^ self ].
	[ aSharedQueue nextPut: aValue ]
		on: Error
		do: [ :e |
			dropped := dropped + 1.
			e return: nil ]
]

{ #category : #printing }
ServiceSubscribers >> printOn: aStream [
	aStream nextPutAll: 'a ServiceSubscribers('; print: self size; nextPutAll: ' sending #'; nextPutAll: selector; nextPut: $)
]
