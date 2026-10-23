"I am the system change notifier (ADR-014 §5; ADR-017 J): on my class side the façade and the sealed reference of the service actor, on my instance side its behaviour. The code-modification methods — Behavior >> addSelector:withMethod: and removeSelector:, ValueClass named:fields:..., SystemDictionary >> at:put: — hand me an immutable SystemChange after their primitive succeeded (notify:, a one-way #changed: message), and each of my turns offers it to my subscribers (ServiceSubscribers): actor references receive systemChanged: aSystemChange, SharedQueues receive the change while they have room — I never wait for a subscriber. Changes are offered in acceptance order (§15.3), so the changes one process makes arrive in the order it made them, with increasing epochs.

subscribe: and unsubscribe: (an ActorReference or the SharedReference of a SharedQueue) are one-way messages, ordered with the subscriber's own modifications; flush is a request that answers — the number of changes published so far — once every message accepted before it has been handled, so a test notifies, flushes, and reads its queue. My class-side initialize spawns the service in the boot phase with a bounded mailbox that admits by waiting (Companion §3.2); nothing is notified before it exists (the early boot phase, a pre-boot image) or from its own turns. The image carries it idle (ADR-017 H). The web class browser of M7 is the first planned subscriber (ADR-014 §5)."
Class {
	#name : #SystemChangeNotifier,
	#superclass : #IdentityObject,
	#instVars : [ 'subscribers', 'published' ],
	#classVars : [ 'Service' ],
	#category : 'System'
}

{ #category : #'class initialization' }
SystemChangeNotifier class >> initialize [
	"Boot phase (ADR-014 §1, §5; ADR-017 J): spawn the service and bind its reference, a constant
	the boot phase seals."
	Service := (Actor spawn: self with: (ActorSpec build: [ :spec |
		spec
			name: 'SystemChangeNotifier';
			capacity: self mailboxCapacity;
			admission: #wait ])) reference
]

{ #category : #constants }
SystemChangeNotifier class >> mailboxCapacity [
	"How many accepted notifications may wait for their turn before a modifying process waits for room."
	^ 1024
]

{ #category : #accessing }
SystemChangeNotifier class >> service [
	"The ActorReference of the service, or nil before the boot phase spawned it."
	^ Service
]

{ #category : #testing }
SystemChangeNotifier class >> isActive [
	"Whether notifications reach the service: it exists and the caller is not one of its turns."
	^ Service notNil and: [ Actor current ~~ Service ]
]

{ #category : #notifying }
SystemChangeNotifier class >> notify: aSystemChange [
	"Hand aSystemChange to the service (a one-way #changed:) after a code modification
	succeeded; answers aSystemChange. Nothing happens while the service is not active."
	self isActive ifFalse: [ ^ aSystemChange ].
	Service send: #changed: with: aSystemChange.
	^ aSystemChange
]

{ #category : #subscribing }
SystemChangeNotifier class >> subscribe: aSubscriber [
	"Offer every later change to aSubscriber, an ActorReference (systemChanged: aSystemChange) or
	the read-write SharedReference of a SharedQueue; a one-way message, InvalidArgument for
	anything else. Answers aSubscriber."
	(ServiceSubscribers isSubscriber: aSubscriber) ifFalse: [ ^ InvalidArgument signal: 'a change subscriber is an ActorReference or the SharedReference of a SharedQueue' ].
	self isActive ifFalse: [ ^ aSubscriber ].
	Service send: #subscribe: with: aSubscriber.
	^ aSubscriber
]

{ #category : #subscribing }
SystemChangeNotifier class >> unsubscribe: aSubscriber [
	"Withdraw a subscription (a one-way message). Answers aSubscriber."
	self isActive ifFalse: [ ^ aSubscriber ].
	Service send: #unsubscribe: with: aSubscriber.
	^ aSubscriber
]

{ #category : #notifying }
SystemChangeNotifier class >> flush [
	"A request answering how many changes the service has published, once every message
	accepted before it has been handled; 0 while the service is not active."
	self isActive ifFalse: [ ^ 0 ].
	^ (Service request: #flush) value
]

{ #category : #initialization }
SystemChangeNotifier >> initialize [
	subscribers := ServiceSubscribers sending: #systemChanged:.
	published := 0
]

{ #category : #notifying }
SystemChangeNotifier >> changed: aSystemChange [
	"A turn of the service: offer aSystemChange to every subscriber."
	published := published + 1.
	subscribers publish: aSystemChange
]

{ #category : #notifying }
SystemChangeNotifier >> flush [
	"A request: how many changes have been published so far."
	^ published
]

{ #category : #subscribing }
SystemChangeNotifier >> subscribe: aSubscriber [
	subscribers add: aSubscriber
]

{ #category : #subscribing }
SystemChangeNotifier >> unsubscribe: aSubscriber [
	subscribers remove: aSubscriber
]

{ #category : #subscribing }
SystemChangeNotifier >> subscriberCount [
	"A request: how many subscribers there are."
	^ subscribers size
]

{ #category : #printing }
SystemChangeNotifier >> printOn: aStream [
	aStream nextPutAll: 'a SystemChangeNotifier('; print: published; nextPutAll: ' published)'
]
