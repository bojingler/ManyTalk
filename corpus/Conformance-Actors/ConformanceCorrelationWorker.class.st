"Fixture of F-34.3-118 (spec §15.9.2; ADR-017 I): the actor B of the correlation-identifier
pattern. Its work turn asks the actor that started the work for the information it needs (a
request A serves at once, because A's starting turn already returned), computes a result from it
and sends A a one-way completion message carrying the correlation identifier; it never waits
for a turn of A that waits for it. Spawned with a role (a String, or nil), the work turn relabels
its process with it before the completion send, so that a ScheduleScript can hold that one send
at the runtime-internal checkpoint #actorSendBeforeAcceptance while A runs an intervening turn
(ADR-017 B.2 step 6)."
Class {
	#name : #ConformanceCorrelationWorker,
	#superclass : #IdentityObject,
	#instVars : [ 'role' ],
	#category : 'Conformance-Actors'
}

{ #category : #'instance creation' }
ConformanceCorrelationWorker class >> newActorBehaviour: aRole [
	"The init turn: aRole labels the completing part of every work turn (nil: no label)."
	^ self new setRole: aRole
]

{ #category : #initialization }
ConformanceCorrelationWorker >> setRole: aRole [
	role := aRole
]

{ #category : #work }
ConformanceCorrelationWorker >> work: anId for: anActorReference [
	"§15.9.2 'B handles the work': request the information from A, compute the result (the
	version seen plus 10) and send A the completion message with the correlation identifier."
	| seen |
	seen := (anActorReference request: #version) value.
	role isNil ifFalse: [ Processor activeProcess name: role ].
	anActorReference send: #complete:result: with: anId with: seen + 10
]
