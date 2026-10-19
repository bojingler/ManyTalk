"I collect the fields of an ActorSpec for ActorSpec build: [ :spec | ... ], the cascade form
(ADR-013 §2, like CapturePlanBuilder): name:, capacity: (or unbounded), admission:, pool:,
priority:, reporter: and arguments: set one field each; build: closes me and answers the spec, after which every
message of mine signals Error. I am an ordinary identity object owned by the process that builds
the spec. The values are checked by Actor spawn:with: (the actorSpawn primitive), not here."
Class {
	#name : #ActorSpecBuilder,
	#superclass : #IdentityObject,
	#instVars : [ 'name', 'capacity', 'admission', 'pool', 'priority', 'reporter', 'arguments', 'closed' ],
	#category : 'Kernel-Actors'
}

{ #category : #initialization }
ActorSpecBuilder >> initialize [
	closed := false
]

{ #category : #building }
ActorSpecBuilder >> name: aString [
	self checkOpen.
	name := aString
]

{ #category : #building }
ActorSpecBuilder >> capacity: anInteger [
	self checkOpen.
	capacity := anInteger
]

{ #category : #building }
ActorSpecBuilder >> unbounded [
	"Declare the mailbox unbounded: bounded only by the runtime's admission capacity for
	accepted messages, whose exhaustion is ResourceExhausted before acceptance (Foundation
	§15.10). Without a declaration the mailbox is bounded by Actor defaultMailboxCapacity."
	self capacity: #unbounded
]

{ #category : #building }
ActorSpecBuilder >> admission: aSymbol [
	"#reject or #wait (Companion §3.2)."
	self checkOpen.
	admission := aSymbol
]

{ #category : #building }
ActorSpecBuilder >> pool: aSymbol [
	self checkOpen.
	pool := aSymbol
]

{ #category : #building }
ActorSpecBuilder >> priority: aBand [
	self checkOpen.
	priority := aBand
]

{ #category : #building }
ActorSpecBuilder >> reporter: anActorReference [
	self checkOpen.
	reporter := anActorReference
]

{ #category : #building }
ActorSpecBuilder >> arguments: anObject [
	self checkOpen.
	arguments := anObject
]

{ #category : #building }
ActorSpecBuilder >> spec [
	"The spec described so far; closes me (sent by ActorSpec build:)."
	self checkOpen.
	closed := true.
	^ ActorSpec name: name capacity: capacity admission: admission pool: pool priority: priority reporter: reporter arguments: arguments
]

{ #category : #private }
ActorSpecBuilder >> checkOpen [
	closed == true ifTrue: [ ^ self error: 'an ActorSpecBuilder is used only inside the block of ActorSpec build:' ]
]
