"Fixture of AuthorityReturnTest (ADR-017 B.4; spec §3.4.1): two actors hand one transfer unit to and
fro. The first one's turn builds the unit, sends it away with keepAliasAndSendTo: and runs an attempt
while it still holds an alias of the unit's root; the second one's turn writes the unit and sends it
back, so that its acceptance makes the storage the first actor's again while that turn's attempt
runs. log is a SharedReference: cell 1 the flag, cells 2 and 3 what the attempt saw."
Class {
	#name : #AuthorityReturnActor,
	#superclass : #IdentityObject,
	#instVars : [ 'log' ],
	#category : 'Kernel-Tests'
}

{ #category : #'instance creation' }
AuthorityReturnActor class >> newActorBehaviour: aLog [
	^ self new setLog: aLog
]

{ #category : #initialization }
AuthorityReturnActor >> setLog: aLog [
	log := aLog
]

{ #category : #turns }
AuthorityReturnActor >> keepAliasAndSendTo: anActorReference [
	"The attempt reads the flag, then the unit's root by the alias once it came back."
	| envelope root seen |
	envelope := TransferResult build: [ (Array new: 1) at: 1 put: 0; yourself ].
	root := envelope root.
	anActorReference send: #changeAndReturn:to: with: envelope with: Actor current.
	seen := AuthorityReturnTest attemptRound: 'message' flag: log reading: [ root at: 1 ].
	log at: 2 put: (seen at: 1).
	log at: 3 put: (seen at: 2)
]

{ #category : #turns }
AuthorityReturnActor >> changeAndReturn: anEnvelope to: anActorReference [
	Checkpoint await: (AuthorityReturnTest mark: #attemptRead round: 'message').
	log at: 1 put: 1.
	anEnvelope root at: 1 put: 1.
	anActorReference send: #accept: with: anEnvelope.
	Checkpoint reach: (AuthorityReturnTest mark: #givenBack round: 'message')
]

{ #category : #turns }
AuthorityReturnActor >> accept: anEnvelope [
	"The unit is this actor's again from the message's acceptance on; the turn has nothing to do."
	^ self
]
