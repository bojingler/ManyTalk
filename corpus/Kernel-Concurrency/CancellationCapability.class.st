"I am a bearer capability to request the cancellation of one independent child (spec §8.11.4;
ADR-011 C.2, C.5): whoever holds me may send cancel (request is a synonym), and passing me
delegates exactly that permission (E-33.6-22) — nothing else: I hold no reference to the target
Process (only its identity hash), no handle, no result. My status is my own lifecycle
observation (§8.11.2): isActive tells whether the target is not yet terminal and nothing about
why it ended; isRequested tells whether a cancellation request is recorded against the live
target. My authority ends with the target's lifecycle (§8.11.4): cancel on an ended target is a
no-op, and the status becomes #ended. Requests are forbidden inside transactions, no-ops included.

My slots are runtime-protected (mt_core::layout::cancellation_capability) and reached by the
cancellation* primitives; I pass every boundary (a protocol object). Issued by
Task >> cancellation (the taskCancellation primitive: principal only, a lifecycle-authority
operation, forbidden in a transaction, §8.11.5); an observation handle can never be upgraded
into me (F-34.3-131)."
Class {
	#name : #CancellationCapability,
	#superclass : #IdentityObject,
	#category : 'Kernel-Concurrency'
}

{ #category : #'instance creation' }
CancellationCapability class >> new [
	"Capabilities are issued by Task >> cancellation (the taskCancellation primitive), never created directly."
	^ self shouldNotImplement
]

{ #category : #controlling }
CancellationCapability >> cancel [
	"Record a cancellation request against the target and wake it (§8.1 stage 1, ADR-011 B.4):
	the request is delivered at the target's next cancellation point; a terminal target is a
	no-op. Forbidden in a transaction (§8.11.4)."
	<primitive: #cancellationCancel>
	^ TransactionEffectError signal: 'a cancellation request is forbidden inside a transaction'
]

{ #category : #controlling }
CancellationCapability >> request [
	"Synonym of cancel (the vocabulary of §8.1: a request is recorded)."
	^ self cancel
]

{ #category : #testing }
CancellationCapability >> isActive [
	"Whether the target is not yet terminal (the capability's own status, §8.11.2)."
	<primitive: #cancellationIsActive>
	self primitiveFailed
]

{ #category : #testing }
CancellationCapability >> isRequested [
	"Whether a cancellation request is recorded against the still-live target (through this
	capability, another one or the Task); false once the target is terminal."
	<primitive: #cancellationIsRequested>
	self primitiveFailed
]

{ #category : #printing }
CancellationCapability >> printOn: aStream [
	aStream nextPutAll: 'a CancellationCapability('; nextPutAll: (self isActive ifTrue: [ 'active' ] ifFalse: [ 'ended' ]); nextPut: $)
]
