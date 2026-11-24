"I am a dependent of the image's code as the dependency registry knows it (ADR-035 K.2; the administrator's decision D140; slice WS-MV1): an immutable value naming who depends — owner, in the change journal's words, 'workspace w…' for an MCP workspace (by its handle), 'browser session 3' for a browser tab (by its session's number) — and how the registry tells it — target, an ActorReference, which receives the one-way message update: aKind with: aSystemChange from: aCodeAspect, or the SharedReference of a SharedQueue, on which the triple { aKind. aSystemChange. aCodeAspect } is put, a read-only Array —, and how many registrations it may hold (limit: 2 000 for a workspace, 500 for a tab).

The registry keeps one dependent per owner: registering for an owner it knows with another target retargets it. A change the owner made itself — its own tool request or one of its evaluations (SystemChange >> isMadeBy:) — is not delivered to it, and re-bases its registrations of what the change touched.

What the registry puts besides changes, in the same order: an Integer, a gap mark — how many notices the target missed, a full queue, or that the image's code changed by a path that announced nothing (the notifier's backstop), so that the dependent reads again what it depends on —; and { #dropped. anInteger. nil }, that the bounded registry dropped that many of the owner's oldest implicit registrations. An actor target gets update: #gap with: anInteger from: nil and update: #dropped with: anInteger from: nil. A target queue never makes the notifier wait: it misses what it has no room for, and is told by a gap mark; a workspace's queue holds noticeLimit notices (100: K.2's undelivered notices, beyond which one gap notice says that more changed). An actor target must not make the notifier wait either: give it an unbounded or a rejecting mailbox (ServiceSubscribers' rule).

I define no =, hash or new of my own (spec §1.7.4); my factories build me over basicNew and complete."
Class {
	#name : #CodeDependent,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #owner, #target, #limit ],
	#category : 'System'
}

{ #category : #constants }
CodeDependent class >> workspaceLimit [
	"How many registrations an MCP workspace holds (ADR-035 K.2's bounds)."
	^ 2000
]

{ #category : #constants }
CodeDependent class >> tabLimit [
	"How many registrations a browser tab holds (ADR-035 K.2's bounds)."
	^ 500
]

{ #category : #constants }
CodeDependent class >> noticeLimit [
	"How many undelivered notices a workspace holds: the capacity of its target queue, beyond which one gap mark says that more changed (ADR-035 K.2)."
	^ 100
]

{ #category : #'instance creation' }
CodeDependent class >> owner: anOwnerWord notifying: aTarget limit: anInteger [
	"A dependent named anOwnerWord, told through aTarget — an ActorReference or a SharedQueue's read-write SharedReference —, holding at most anInteger registrations; InvalidArgument for another target."
	(ServiceSubscribers isSubscriber: aTarget) ifFalse: [ ^ InvalidArgument signal: 'a dependent''s target is an ActorReference or the SharedReference of a SharedQueue' ].
	(anOwnerWord isKindOf: String) ifFalse: [ ^ InvalidArgument signal: 'a dependent''s owner is a String' ].
	(anInteger isInteger and: [ anInteger > 0 ]) ifFalse: [ ^ InvalidArgument signal: 'a dependent''s limit is a positive Integer' ].
	^ self basicNew setOwner: anOwnerWord asString target: aTarget limit: anInteger; complete
]

{ #category : #'instance creation' }
CodeDependent class >> workspace: aHandle notifying: aTarget [
	"An MCP workspace's dependent: owner 'workspace ' and the handle, as the change journal writes it (ToolSession >> writer), at most workspaceLimit registrations."
	^ self owner: 'workspace ', aHandle asString notifying: aTarget limit: self workspaceLimit
]

{ #category : #'instance creation' }
CodeDependent class >> tab: aSessionNumber notifying: aTarget [
	"A browser tab's dependent: owner 'browser session ' and its number (ToolSession >> writer), at most tabLimit registrations."
	^ self owner: 'browser session ', aSessionNumber printString notifying: aTarget limit: self tabLimit
]

{ #category : #'instance creation' }
CodeDependent class >> on: aDependent [
	"aDependent as a CodeDependent: itself, or an ActorReference or a SharedQueue's SharedReference standing for itself — its owner the target's printString, a workspace's limit (CodeAspect >> addDependent:'s plain form)."
	(aDependent isKindOf: self) ifTrue: [ ^ aDependent ].
	^ self owner: (self ownerWordOf: aDependent) notifying: aDependent limit: self workspaceLimit
]

{ #category : #'instance creation' }
CodeDependent class >> ownerWordOf: aDependentOrOwner [
	"The owner a dependent, an owner word or a target standing for itself names."
	(aDependentOrOwner isKindOf: self) ifTrue: [ ^ aDependentOrOwner owner ].
	(aDependentOrOwner isKindOf: String) ifTrue: [ ^ aDependentOrOwner ].
	^ 'target ', aDependentOrOwner hash printString
]

{ #category : #initialization }
CodeDependent >> setOwner: anOwnerWord target: aTarget limit: anInteger [
	owner := anOwnerWord.
	target := aTarget.
	limit := anInteger
]

{ #category : #accessing }
CodeDependent >> owner [
	"Who depends, in the change journal's words ('workspace w…', 'browser session 3')."
	^ owner
]

{ #category : #accessing }
CodeDependent >> target [
	"The ActorReference or the SharedQueue's SharedReference the registry tells."
	^ target
]

{ #category : #accessing }
CodeDependent >> limit [
	"How many registrations the owner holds at most."
	^ limit
]

{ #category : #testing }
CodeDependent >> isActor [
	"Whether the target is an actor (update:with:from:) rather than a queue (the triple)."
	^ target isKindOf: ActorReference
]

{ #category : #printing }
CodeDependent >> printOn: aStream [
	aStream nextPutAll: 'CodeDependent('; nextPutAll: owner; nextPut: $)
]
