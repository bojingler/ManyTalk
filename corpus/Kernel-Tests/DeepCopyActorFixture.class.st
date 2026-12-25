"Fixture of DeepCopyContextTest (slices WS-K73 and WS-K75; D180): an actor behaviour whose turns
deep-copy what they hold. Its state, a nested collection its init turn builds, is actor-owned: a
turn reads it, and what the turn allocates, through turn authority (§14.1). A TaskScope fork inside
a turn allocates under its default allocation lease into the actor's region (§4.3, §14.2). Each
observation answers a Symbol (DeepCopyContextTest class >> outcomeOf:), a value, which crosses
back as the request's reply."
Class {
	#name : #DeepCopyActorFixture,
	#superclass : #IdentityObject,
	#instVars : [ 'state' ],
	#category : 'Kernel-Tests'
}

{ #category : #initialization }
DeepCopyActorFixture >> initialize [
	state := OrderedCollection with: (OrderedCollection with: 1)
]

{ #category : #observing }
DeepCopyActorFixture >> observeTurn [
	"In the turn: #copied when a deep copy of the actor's state copies its element, and when the
	turn's deep copy of what it allocates copies it."
	| copy |
	copy := state deepCopy.
	^ DeepCopyContextTest flags: (Array
		with: (copy first == state first) not
		with: copy first asArray = #(1) asArray
		with: DeepCopyContextTest freshOutcome == #copied)
]

{ #category : #observing }
DeepCopyActorFixture >> observeFork [
	"The outcome of a deep copy of a collection that a TaskScope fork of the turn allocates in the
	actor's region under its default allocation lease."
	^ TaskScope run: [ :scope |
		| observed |
		observed := scope fork: [ DeepCopyContextTest freshOutcome ].
		scope join.
		observed value ]
]
