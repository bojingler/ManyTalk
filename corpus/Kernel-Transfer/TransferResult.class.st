"I am what a transfer-mode child answers (spec §4.18.2, §33.5; ADR-011 C.2, C.3, C.5): the
unit the result lives in and the root object inside it. TransferResult class >> root:unit: (the
transferResultCreate primitive) builds me for the current process, which must own the whole
sealed unit (OwnershipError; InvalidArgument for anything but a TransferUnit, TransferStateError
for a dissolved one) and whose root must be storage in the unit or a value, shared or protocol
object (BoundaryViolation); creating me transfers nothing. At the producer's settlement
the runtime validates the root and the current outgoing references of the unit's members for the
recipient (§4.17.2, §4.17.4; TransferUnit), publishes the unit into escrow (§4.18.3, behind the #escrowPublishBeforeAcceptance
and #escrowPublished checkpoints) and the recipient's TransferReceiver becomes ready; a receiver
that abandoned first sends the unit to managed discard while the producer's outcome stays
succeeded (§4.20.2); an invalid descriptor or an inadmissible outgoing reference fails the
producer with a safe BoundaryViolation and the endpoint with it. I am a read-only identity
object (tag VALUE; mt_core::layout::transfer_result) that is rejected at every boundary except
as the result of a transfer-mode child (§7.5). TransferResult class >> build: (§33.5: an
OwnedRegion created, allocated into with allocateDuring:, defined as a unit and wrapped;
forbidden in a transaction) arrives with the M2 corpus stream (ADR-011 H.3)."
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

{ #category : #'instance creation' }
TransferResult class >> root: anObject unit: aTransferUnit [
	"The transfer-result descriptor naming aTransferUnit (a sealed unit the current process
	owns entirely, §4.18.2) and anObject, storage in the unit or a value whose embedded
	references are admissible for the recipient after transfer. Forbidden in a transaction."
	<primitive: #transferResultCreate>
	(aTransferUnit isKindOf: TransferUnit) ifFalse: [ ^ InvalidArgument signal: 'root:unit: takes a TransferUnit' ].
	aTransferUnit isSealed ifFalse: [ ^ TransferStateError signal: 'the unit has been dissolved' ].
	^ OwnershipError signal: 'the producer must own the whole unit it publishes (§4.18.2)'
]

{ #category : #accessing }
TransferResult >> unit [
	"The TransferUnit descriptor of the sealed unit."
	^ unit
]

{ #category : #accessing }
TransferResult >> root [
	"The root object the recipient receives from claim."
	^ root
]

{ #category : #printing }
TransferResult >> printOn: aStream [
	aStream nextPutAll: 'a TransferResult('; print: unit; nextPut: $)
]
