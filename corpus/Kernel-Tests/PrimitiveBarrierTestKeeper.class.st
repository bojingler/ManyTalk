"Fixture of PrimitiveBarrierTest, and of ByteCopyTest's refused buffer (branch TESSERA, ADR-T01
F row H11): an actor behaviour that keeps the root of the transfer envelope it receives. The
unit is the actor's from the envelope's acceptance on (ADR-017 B.4, §15.2), so the sender's
retained alias of the root grants nothing. In later turns the keeper answers
shareable facts about what it keeps: the bytes of a ByteBuffer, whether construction storage was
completed, whether an exception has a signal context. The test checks through them, from outside
the actor, that a refused primitive left the foreign storage untouched."
Class {
	#name : #PrimitiveBarrierTestKeeper,
	#superclass : #IdentityObject,
	#instVars : [ 'kept' ],
	#category : 'Kernel-Tests'
}

{ #category : #transfer }
PrimitiveBarrierTestKeeper >> keep: anEnvelope [
	"The turn that takes a transfer envelope: its root is actor-owned storage now."
	kept := anEnvelope root
]

{ #category : #observing }
PrimitiveBarrierTestKeeper >> keptBytes [
	"The bytes of the kept ByteBuffer, as a completed ByteArray (a value, so the reply crosses)."
	^ kept asByteArray
]

{ #category : #observing }
PrimitiveBarrierTestKeeper >> keptIsCompleted [
	"Whether the kept construction storage has been completed into a value."
	^ kept isCompleted
]

{ #category : #observing }
PrimitiveBarrierTestKeeper >> keptSignalContextIsNil [
	"Whether the kept exception is still unsignalled: no signal context recorded."
	^ kept signalContext isNil
]
