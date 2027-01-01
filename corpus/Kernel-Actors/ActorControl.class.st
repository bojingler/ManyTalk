"I am the owner-bound control handle of an actor (ADR-017 A.1, E.2; §15.7): Actor spawn: answers
me to the spawning process, and Actor currentControl answers me to a turn of the actor itself.
My slots — the actor, my principal and the actor's reference (mt_core::layout::actor_control) —
are runtime-protected. Being owner-bound I never cross a boundary (ADR-011 C.5, like a Task):
reference answers the shareable ActorReference to my principal only (OwnershipError otherwise),
state observes the lifecycle, and close is the authorized termination request of §15.7.

close linearizes #closing under the actor's lock — sends racing with it are ordered against that
point — and then: new sends fail with ActorUnavailable and the senders waiting for capacity are
woken to learn it; queued messages never start: queued requests fail with ActorTerminated and
queued one-way messages are reported to the actor's reporter as discarded; the active turn's
cancellation is requested and it settles as usual (cooperatively: a turn that does not cooperate
delays termination); then #terminated is established. Closing a terminated actor does nothing.
Termination returns no accepted transfer: the actor's regions stay its own, unreachable by
anyone (§15.8). Only my principal, or a turn of the actor itself, may close (OwnershipError).
For scripted tests, close arrives at the runtime-internal checkpoints #actorClosing before the
transition and #actorClosed after it — the queue drained, the waiting senders woken — before it
answers (ADR-017 G, ADR-018 I): a send a script orders after #actorClosed finds the actor
closing.
After termination the actor's record is reclaimed once nothing refers to it any more (ADR-017,
M4 slice 0); I keep answering as before — state #terminated, close doing nothing, reference to
my principal — and the actor's regions keep its id, which no later actor carries."
Class {
	#name : #ActorControl,
	#superclass : #IdentityObject,
	#category : 'Kernel-Actors'
}

{ #category : #'instance creation' }
ActorControl class >> new [
	"Controls are created by Actor class >> spawn: and Actor class >> currentControl, never directly."
	^ self shouldNotImplement
]

{ #category : #accessing }
ActorControl >> reference [
	"The actor's shareable ActorReference; my principal only."
	<primitive: #actorControlReference>
	^ OwnershipError signal: 'only the principal of an actor control may take its reference'
]

{ #category : #accessing }
ActorControl >> state [
	"#accepting, #closing or #terminated (§15.7)."
	<primitive: #actorState>
	self primitiveFailed
]

{ #category : #controlling }
ActorControl >> close [
	"The authorized termination request of §15.7 (see the class comment); answers the receiver.
	Signals OwnershipError unless the current process is my principal or a turn of the actor,
	and TransactionEffectError inside a transaction."
	<primitive: #actorClose>
	^ OwnershipError signal: 'only the principal of an actor control, or the actor itself, may close it'
]

{ #category : #controlling }
ActorControl >> terminate [
	"Ask the actor to end, as close does (spec §15.12.3, §15.7). If its initialization hasn't ended, that is asked to cancel."
	^ self close
]

{ #category : #printing }
ActorControl >> printOn: aStream [
	aStream nextPutAll: 'an ActorControl'
]
