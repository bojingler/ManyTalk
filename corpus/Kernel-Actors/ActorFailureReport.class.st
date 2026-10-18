"I am what an actor's reporter receives (spec §15.4, §15.7 step 5; ADR-017 C.6, E.2): a
read-only identity object the runtime builds and delivers as the one-way message actorFailure:
to the reporter the actor was spawned with. kind is #failed for a one-way turn that ended in an
unhandled failure — description is then the safe FailureDescription of the trusted encoder, never
the turn's exception graph (§15.4: no actor-owned mutable graph, no live turn context) — and
#discarded for a one-way message that closing removed before its turn started (selector only, no
arguments). actor is the reporting actor's reference, selector the message's selector.

A one-way failure goes to the declared reporter, never to the sender's handler stack (§15.4).
An actor spawned without one reports to the default reporter, the Transcript service (Actor
defaultReporter; ADR-017 open question 9), which writes one line per report; an actor that has
no reporter at all — spawned in the early boot phase before the service, or the service itself
— gets that line written to the host's transcript device by the runtime. A report that cannot
be delivered — the reporter is closed, its mailbox is full, or it is the failing actor itself —
is dropped and counted (RuntimeDiagnostics actors)."
Class {
	#name : #ActorFailureReport,
	#superclass : #IdentityObject,
	#instVars : [ 'actor', 'selector', 'kind', 'description' ],
	#category : 'Kernel-Actors'
}

{ #category : #'instance creation' }
ActorFailureReport class >> new [
	"Reports are created by the runtime when it reports a failed or discarded message."
	^ self shouldNotImplement
]

{ #category : #accessing }
ActorFailureReport >> actor [
	"The ActorReference of the reporting actor."
	^ actor
]

{ #category : #accessing }
ActorFailureReport >> selector [
	"The selector of the failed or discarded message."
	^ selector
]

{ #category : #accessing }
ActorFailureReport >> kind [
	"#failed or #discarded."
	^ kind
]

{ #category : #accessing }
ActorFailureReport >> description [
	"The FailureDescription of a failed turn, nil for a discarded message."
	^ description
]

{ #category : #testing }
ActorFailureReport >> isFailed [
	^ kind == #failed
]

{ #category : #testing }
ActorFailureReport >> isDiscarded [
	^ kind == #discarded
]

{ #category : #printing }
ActorFailureReport >> printOn: aStream [
	aStream nextPutAll: 'an ActorFailureReport('; print: kind; space; print: selector; nextPut: $)
]
