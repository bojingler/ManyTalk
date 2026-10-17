"I am what a transfer-mode child answers (spec §4.18, §33.5; ADR-011 C.2, C.3, C.5): the unit
the result lives in and the root object inside it. At the producer's settlement the runtime
validates the unit's outgoing references and the root, publishes the unit into escrow (§4.18.3,
behind the #escrowPublishBeforeAcceptance and #escrowPublished checkpoints) and the recipient's
TransferReceiver becomes ready; a receiver that abandoned first sends the unit to managed
discard while the producer's outcome stays succeeded (§4.20.2). I am a read-only identity object
(tag VALUE; mt_core::layout::transfer_result) that is rejected at every boundary except as the
result of a transfer-mode child (§7.5). TransferResult class >> root:unit: and build: (§33.5:
an OwnedRegion created, allocated into with allocateDuring:, defined as a unit and wrapped;
forbidden in a transaction) arrive with the M2 corpus stream (ADR-011 H.3)."
Class {
	#name : #TransferResult,
	#superclass : #IdentityObject,
	#instVars : [ 'unit', 'root' ],
	#category : 'Kernel-Transfer'
}

{ #category : #'instance creation' }
TransferResult class >> new [
	"Results are built with root:unit: or build: (§33.5), never with new."
	^ self shouldNotImplement
]
