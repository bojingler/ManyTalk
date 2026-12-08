"Fixture of OwnedByCallerTest (slice WS-K73; D174 (3)): an actor behaviour whose turns observe
what they hold as their own. Its state, a nested collection its init turn builds, is actor-owned:
a turn holds it, and what the turn allocates, as its own through turn authority (§14.1). A
TaskScope fork inside a turn allocates under its default allocation lease into the actor's region
(§4.3, §14.2), which it holds as its own while it runs. Each observation answers a Symbol of t and
f (OwnedByCallerTest class >> flags:), a value, which crosses back as the request's reply."
Class {
	#name : #OwnedByCallerActorFixture,
	#superclass : #IdentityObject,
	#instVars : [ 'state' ],
	#category : 'Kernel-Tests'
}

{ #category : #initialization }
OwnedByCallerActorFixture >> initialize [
	state := OrderedCollection with: (OrderedCollection with: 1)
]

{ #category : #observing }
OwnedByCallerActorFixture >> observeTurn [
	"In the turn: whether the actor's state and its element are the turn's own and deepCopy copies
	both, then whether the turn holds what it allocates as its own."
	| copy |
	copy := state deepCopy.
	^ OwnedByCallerTest flags: (Array
		with: state isOwnedByCaller
		with: state first isOwnedByCaller
		with: (copy first == state first) not
		with: OwnedByCallerTest freshObservation == #ttt)
]

{ #category : #observing }
OwnedByCallerActorFixture >> observeFork [
	"The observation of a collection that a TaskScope fork of the turn allocates in the actor's
	region under its default allocation lease."
	^ TaskScope run: [ :scope |
		| observed |
		observed := scope fork: [ OwnedByCallerTest freshObservation ].
		scope join.
		observed value ]
]
