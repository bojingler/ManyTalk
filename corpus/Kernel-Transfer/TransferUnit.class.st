"I am the descriptor of a transfer unit (spec §4.17; ADR-011 C.2, C.5): a sealed owned region
that moves between owners as a whole. It can move if each of its members may: each object in it that
somebody still holds, whether or not the root of the transfer leads there (§4.17.4). Otherwise the
transfer fails with BoundaryViolation, and the unit stays with its owner. A member may not go along
if it refers to storage of the owner outside the region, or if it is a block, a context or an
exception that a settled child left there, since that belongs to the execution that created it. Who
builds a unit and goes on with a helper object of that kind lets go of it before the transfer, by
assigning nil for example, or makes it outside the region. What nobody holds stays behind, and a
weak reference to it is cleared. TransferUnit class >> define: seals an owned, unsealed
region that holds no incompatible borrow and no shared or runtime storage (transferUnitDefine;
OwnershipError, RegionSealed, TransactionEffectError); unseal reverses it while the unit is
neither in escrow nor being accepted (§4.17.3, TransferStateError). I name the region and the
runtime unit id and grant nothing (§4.11.2): the sealing and escrow state live in the authority
tables and the endpoint record. I am a read-only identity object (tag VALUE;
mt_core::layout::transfer_unit) that passes every boundary. Created by the runtime only."
Class {
	#name : #TransferUnit,
	#superclass : #IdentityObject,
	#instVars : [ 'region', 'unit' ],
	#category : 'Kernel-Transfer'
}

{ #category : #'instance creation' }
TransferUnit class >> new [
	"Units are defined over an owned region by TransferUnit class >> define: (the transferUnitDefine primitive), never created directly."
	^ self shouldNotImplement
]

{ #category : #'instance creation' }
TransferUnit class >> define: anOwnedRegion [
	"Seal anOwnedRegion (an OwnedRegion of the current process) into a transfer unit and answer
	its descriptor (§4.17.1). The region must be owned by the current process and not already
	sealed; allocation into it and structural change are rejected with RegionSealed from now on,
	until unseal or a transfer, in a block of allocateDuring: that still selects it too.
	Forbidden in a transaction."
	<primitive: #transferUnitDefine>
	(anOwnedRegion isKindOf: OwnedRegion) ifFalse: [ ^ InvalidArgument signal: 'define: takes an OwnedRegion' ].
	anOwnedRegion isSealed ifTrue: [ ^ RegionSealed signal: 'the region is already sealed' ].
	^ OwnershipError signal: 'only the owner of the region may define a transfer unit over it'
]

{ #category : #accessing }
TransferUnit >> region [
	"The RegionDescriptor of the sealed region."
	^ region
]

{ #category : #testing }
TransferUnit >> isSealed [
	"Whether the region is still sealed (by this unit or, after unseal and a new define:, by another)."
	^ region isSealed
]

{ #category : #sealing }
TransferUnit >> unseal [
	"Dissolve the unit (§4.17.3): the region is unsealed again. Only the owner may, and only
	while the unit is neither in escrow nor being accepted; a unit that was already dissolved
	answers TransferStateError."
	<primitive: #transferUnitUnseal>
	self isSealed ifFalse: [ ^ TransferStateError signal: 'the unit is already dissolved' ].
	^ OwnershipError signal: 'only the owner of the region may unseal it'
]

{ #category : #printing }
TransferUnit >> printOn: aStream [
	aStream nextPutAll: 'a TransferUnit('; print: unit; nextPut: $)
]
