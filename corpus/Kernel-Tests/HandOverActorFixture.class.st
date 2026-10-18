"Fixture of HandOverTest >> testActorTurnsHandOverTheBehaviour (ADR-015 §2 H5, §6): an actor
behaviour owning an Array that every turn checks, word by word and byte by byte, against the
pattern the previous turn wrote — plainly, without a fence — and then refills with its own
round's pattern. Each turn is a fresh process that any worker may run; the actor's lock at the
mailbox dequeue and at the turn end is the only synchronization between two turns (ADR-017 C)."
Class {
	#name : #HandOverActorFixture,
	#superclass : #IdentityObject,
	#instVars : [ 'words', 'round', 'mismatches' ],
	#category : 'Kernel-Tests'
}

{ #category : #'instance creation' }
HandOverActorFixture class >> newActorBehaviour: aSize [
	"The init turn: an Array of aSize slots holding round 0's pattern."
	^ self new setSize: aSize
]

{ #category : #initialization }
HandOverActorFixture >> setSize: aSize [
	words := HandOverTest filled: aSize round: 0.
	round := 0.
	mismatches := 0
]

{ #category : #turns }
HandOverActorFixture >> nextRound [
	"Check the previous turn's words, then write this turn's."
	mismatches := mismatches + (HandOverTest mismatchesIn: words round: round).
	round := round + 1.
	HandOverTest fill: words round: round
]

{ #category : #accessing }
HandOverActorFixture >> round [
	^ round
]

{ #category : #accessing }
HandOverActorFixture >> mismatches [
	"Every mismatch the turns saw, and those of a check of the last round's words now."
	^ mismatches + (HandOverTest mismatchesIn: words round: round)
]
