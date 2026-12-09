"Fixture of SharedCopyTest (slice WS-K75; D180): an object whose class defines a deepCopyInto: of
its own that creates a future — an independent creation (§16.6) —, as an application's own deep
copy might start work. An owned one's deep copy runs it outside any transaction; a shared one's
runs it inside the walk's one transaction, where the creation is refused before effect
(TransactionEffectError), the refusal arriving at the caller as its reconstruction."
Class {
	#name : #SharedCopyEffectFixture,
	#superclass : #IdentityObject,
	#instVars : [ 'answer' ],
	#category : 'Kernel-Tests'
}

{ #category : #accessing }
SharedCopyEffectFixture >> answer [
	^ answer
]

{ #category : #accessing }
SharedCopyEffectFixture >> answer: anObject [
	answer := anObject
]

{ #category : #copying }
SharedCopyEffectFixture >> deepCopyInto: copies [
	"Super's deep copy, whose answer is then computed by a future."
	| copy |
	copy := super deepCopyInto: copies.
	copy answer: [ 42 ] future value.
	^ copy
]
