"I describe an actor to spawn (ADR-017 E.1; Actor spawn:with:): a value whose fields the
actorSpawn primitive reads by position (mt_core::layout::actor_spec).

- name: a String naming the actor in diagnostics, printing and the turns' process names, or nil;
- capacity: the mailbox capacity, a positive Integer counting accepted messages whose turns
  have not started (Companion §3.1); #unbounded for a mailbox bounded only by the runtime's
  admission capacity, whose exhaustion is ResourceExhausted before acceptance; or nil for the
  published default capacity, Actor defaultMailboxCapacity (1024 unless manytalk
  --mailbox-capacity says otherwise; Foundation §15.10, slice A14);
- admission: what a send to a full mailbox does — #reject (MailboxFull), the default, or #wait
  (the sender waits, without holding a worker, until a slot is handed to it; Companion
  §3.2–3.6). A send never waits for runtime admission resources: their exhaustion is
  ResourceExhausted under both (Companion §3.7);
- pool: #default or #secondary, the pool of the turns (§13.3, §6.6), or nil for the spawner's;
- priority: the base priority band of the turns (0 low, 1 normal, 2 high), or nil for the
  spawner's;
- reporter: the ActorReference that receives actorFailure: reports of failed and discarded
  one-way messages (§15.4), or nil for the default reporter, the Transcript service (Actor
  spawn:with: fills it in; ADR-017 open question 9);
- arguments: the argument of newActorBehaviour: in the init turn, deeply shareable (a value, a
  literal, an actor reference, a protocol object), or nil.

ActorSpec build: [ :spec | spec name: 'ledger'; capacity: 16; admission: #wait ] is the cascade
form over an ActorSpecBuilder (ADR-013 §2, like CapturePlan build:). Every field is part of my
equality key. Being a value I cross boundaries when my fields do. An instance that is not
completed is its maker's own storage; it spawns an actor too, which has my fields as they were
read, once, when it was created."
Class {
	#name : #ActorSpec,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #name, #capacity, #admission, #pool, #priority, #reporter, #arguments ],
	#category : 'Kernel-Actors'
}

{ #category : #'instance creation' }
ActorSpec class >> build: aBlock [
	"Evaluate aBlock with a fresh ActorSpecBuilder and answer the spec it describes; the builder
	is owned by the current process and used only inside aBlock."
	| builder |
	builder := ActorSpecBuilder new.
	aBlock value: builder.
	^ builder spec
]

{ #category : #'instance creation' }
ActorSpec class >> name: aString capacity: aCapacity admission: anAdmission pool: aPool priority: aBand reporter: aReporter arguments: anObject [
	"The spec with every field given (nil for a default)."
	^ self basicNew
		setName: aString capacity: aCapacity admission: anAdmission pool: aPool priority: aBand reporter: aReporter arguments: anObject;
		complete
]

{ #category : #'instance creation' }
ActorSpec class >> named: aString [
	"An actor named aString, its mailbox bounded by the default capacity."
	^ self name: aString capacity: nil admission: nil pool: nil priority: nil reporter: nil arguments: nil
]

{ #category : #'instance creation' }
ActorSpec class >> reporter: anActorReference [
	"An unnamed actor reporting to anActorReference, its mailbox bounded by the default capacity."
	^ self name: nil capacity: nil admission: nil pool: nil priority: nil reporter: anActorReference arguments: nil
]

{ #category : #initialization }
ActorSpec >> setName: aString capacity: aCapacity admission: anAdmission pool: aPool priority: aBand reporter: aReporter arguments: anObject [
	name := aString.
	capacity := aCapacity.
	admission := anAdmission.
	pool := aPool.
	priority := aBand.
	reporter := aReporter.
	arguments := anObject
]

{ #category : #accessing }
ActorSpec >> name [
	^ name
]

{ #category : #accessing }
ActorSpec >> capacity [
	"The mailbox capacity, #unbounded, or nil for the default capacity."
	^ capacity
]

{ #category : #accessing }
ActorSpec >> admission [
	"#reject or #wait (nil means #reject)."
	^ admission
]

{ #category : #accessing }
ActorSpec >> pool [
	^ pool
]

{ #category : #accessing }
ActorSpec >> priority [
	^ priority
]

{ #category : #accessing }
ActorSpec >> reporter [
	^ reporter
]

{ #category : #accessing }
ActorSpec >> arguments [
	^ arguments
]

{ #category : #copying }
ActorSpec >> withReporter: anActorReference [
	"The same spec with anActorReference as its reporter."
	^ self class name: name capacity: capacity admission: admission pool: pool priority: priority reporter: anActorReference arguments: arguments
]

{ #category : #copying }
ActorSpec >> withArguments: anObject [
	"The same spec with anObject as the arguments of the behaviour class's newActorBehaviour: (slice WS-MV3b: the change journal's carrier, System's ChangeJournalCarrier)."
	^ self class name: name capacity: capacity admission: admission pool: pool priority: priority reporter: reporter arguments: anObject
]

{ #category : #printing }
ActorSpec >> printOn: aStream [
	aStream nextPutAll: 'ActorSpec('.
	name ifNotNil: [ :n | aStream print: n ].
	capacity ifNotNil: [ :c | aStream nextPutAll: ' capacity: '; print: c ].
	admission ifNotNil: [ :a | aStream nextPutAll: ' admission: '; print: a ].
	aStream nextPut: $)
]
