"Fixture of TransactionReadObjectsTest (ADR-T01 F row H14; slice tessera-hood-readset): an
identity object with two instance variables, state and other, read by bytecode in its accessors,
and the behaviour of an actor holding two Arrays of its own in them, which a turn reads inside a
recording Transaction atomic:, the way a TESSERA home's turn reads the home's objects. The turn
answers what Transaction readObjects said as a read-only record of a count and a Boolean, since
the actor-owned objects themselves cannot cross the reply."
Class {
	#name : #TransactionReadObjectsFixture,
	#superclass : #IdentityObject,
	#instVars : [ 'state', 'other' ],
	#category : 'Kernel-Tests'
}

{ #category : #'instance creation' }
TransactionReadObjectsFixture class >> newActorBehaviour: arguments [
	"The init turn: the behaviour with its two actor-owned Arrays."
	^ self new setUp
]

{ #category : #initialization }
TransactionReadObjectsFixture >> setUp [
	state := Array new: 2.
	other := Array new: 1
]

{ #category : #accessing }
TransactionReadObjectsFixture >> state [
	^ state
]

{ #category : #accessing }
TransactionReadObjectsFixture >> state: anObject [
	state := anObject
]

{ #category : #accessing }
TransactionReadObjectsFixture >> other [
	^ other
]

{ #category : #turns }
TransactionReadObjectsFixture >> readInATransaction [
	"Read state twice and other once inside a recording transaction of this turn, store into
	other, and read an object the transaction allocates; answer { the number of read objects.
	whether they are this behaviour — whose slots the reads of state and other read —, state and
	other, in the order of their first reads }."
	| read |
	read := Transaction atomic: [ | fresh |
		Transaction recordReads.
		state at: 1.
		other at: 1.
		state at: 2.
		other at: 1 put: #stored.
		fresh := Array new: 1.
		fresh at: 1.
		Transaction readObjects ].
	^ { read size. TransactionReadObjectsTest is: read exactly: { self. state. other } }
		asReadOnlyCopy
]
