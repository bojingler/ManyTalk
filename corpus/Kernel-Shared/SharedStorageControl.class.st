"I am the owner-bound management capability of a SharedStorage (spec §4.14; ADR-011 C.2,
C.5): answered by SharedStorage class >> managedSize:initial: to the creating principal, I
derive the bearer references — readWrite and readOnly (sharedControlReference) — for that
principal alone and fail with OwnershipError for anyone else. Copying a reference to me does not
change my principal, and I never cross a boundary (rejected, like RegionControl). My slots — the
storage and the principal — are runtime-protected (mt_core::layout::shared_storage_control).
The protocol arrives with the M2 corpus stream (ADR-011 H.2)."
Class {
	#name : #SharedStorageControl,
	#superclass : #IdentityObject,
	#category : 'Kernel-Shared'
}

{ #category : #'instance creation' }
SharedStorageControl class >> new [
	"Controls are answered by SharedStorage class >> managedSize:initial:, never created directly."
	^ self shouldNotImplement
]
