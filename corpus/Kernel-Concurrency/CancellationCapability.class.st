"I am a bearer capability to request the cancellation of one independent child (spec §8.11.4;
ADR-011 C.2, C.5): whoever holds me may send cancel, and passing me delegates that permission
(E-33.6-22). I hold no reference to the target Process — only its identity hash — and my status
(#active or #ended) is my own lifecycle observation (§8.11.2), so isActive tells whether the
target is not yet terminal and nothing about why it ended. cancel on an ended target is a no-op.
My slots are runtime-protected (mt_core::layout::cancellation_capability) and reached by the
cancellation* primitives; I pass every boundary. Issued by Task >> cancellation (principal only,
forbidden in a transaction); the protocol arrives with the M2 corpus stream (ADR-011 H.1)."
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
