"I am the descriptor of a transfer unit (spec §4.17; ADR-011 C.2, C.5): a sealed owned region
that moves between owners as a whole. TransferUnit class >> define: seals an owned, unsealed
region that holds no incompatible borrow and no shared or runtime storage (transferUnitDefine;
OwnershipError, RegionSealed, TransactionEffectError); unseal reverses it while the unit is
neither in escrow nor being accepted (§4.17.3, TransferStateError). I name the region and the
runtime unit id and grant nothing (§4.11.2): the sealing and escrow state live in the authority
tables and the endpoint record. I am a read-only identity object (tag VALUE;
mt_core::layout::transfer_unit) that passes every boundary. Created by the runtime; the protocol
(define:, unseal, region) arrives with the M2 corpus stream (ADR-011 H.3)."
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
