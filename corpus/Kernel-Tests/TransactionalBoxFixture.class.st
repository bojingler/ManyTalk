"Fixture of TransactionalCollectionTest's bytecode leg of ADR-020 J.3 (slice WS-F4.2): one
instance variable read and written by the instance-variable bytecodes of contents and contents:
— no primitive in between —, so that a candidate's access to a box lent to a preceding position
meets the barrier's slow path in the bytecode loop and parks under a ReExecute frame for its
turn."
Class {
	#name : #TransactionalBoxFixture,
	#superclass : #IdentityObject,
	#instVars : [ 'contents' ],
	#category : 'Kernel-Tests'
}

{ #category : #accessing }
TransactionalBoxFixture >> contents [
	"The contents, read by an instance-variable load."
	^ contents
]

{ #category : #accessing }
TransactionalBoxFixture >> contents: anObject [
	"Store anObject by an instance-variable store."
	contents := anObject
]
