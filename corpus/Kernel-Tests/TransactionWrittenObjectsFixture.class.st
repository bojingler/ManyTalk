"Fixture of TransactionWrittenObjectsTest (ADR-T01 F row H2; slice tessera-hood-tx-float): an
actor behaviour holding two Arrays of its own, which a turn writes inside Transaction atomic:,
the way a TESSERA home's turn writes the home's objects (ADR-T01 C.1). The turn answers what
Transaction writtenObjects said as a read-only record of a count and a Boolean, since the
actor-owned objects themselves cannot cross the reply."
Class {
	#name : #TransactionWrittenObjectsFixture,
	#superclass : #IdentityObject,
	#instVars : [ 'state', 'other' ],
	#category : 'Kernel-Tests'
}

{ #category : #'instance creation' }
TransactionWrittenObjectsFixture class >> newActorBehaviour: arguments [
	"The init turn: the behaviour with its two actor-owned Arrays."
	^ self new setUp
]

{ #category : #initialization }
TransactionWrittenObjectsFixture >> setUp [
	state := Array new: 2.
	other := Array new: 1
]

{ #category : #turns }
TransactionWrittenObjectsFixture >> writeInATransaction [
	"Write state twice and other once inside a transaction of this turn, and an object the
	transaction allocates; answer { the number of written objects. whether they are state and
	other, in the order of their first writes }."
	| written |
	written := Transaction atomic: [ | fresh |
		state at: 1 put: #one.
		other at: 1 put: #two.
		state at: 2 put: #three.
		fresh := Array new: 1.
		fresh at: 1 put: state.
		Transaction writtenObjects ].
	^ { written size. TransactionWrittenObjectsTest is: written exactly: { state. other } }
		asReadOnlyCopy
]
