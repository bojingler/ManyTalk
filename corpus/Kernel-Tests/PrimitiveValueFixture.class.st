"What a cleanup is given in place of a block: its value is a primitive that reads the receiver. So the
unwinder does not start a block that runs in later steps, but reads, and may have to wait, in the very
step that delivers the cancellation (CleanupCancellationTest)."
Class {
	#name : #PrimitiveValueFixture,
	#superclass : #IdentityObject,
	#instVars : [ 'held' ],
	#category : 'Kernel-Tests'
}

{ #category : #accessing }
PrimitiveValueFixture >> held [
	^ held
]

{ #category : #evaluating }
PrimitiveValueFixture >> value [
	<primitive: #shallowCopy>
	^ self primitiveFailed
]
