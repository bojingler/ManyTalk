"I am a bearer capability for the cells of one SharedStorage (spec §4.14.3; ADR-011 C.2, E):
my two runtime-protected slots name the storage and my mode (#readWrite or #readOnly;
mt_core::layout::shared_reference). at: and at:put: are the versioned-cell protocol (1-based;
SubscriptOutOfBounds before any cell access; the stored value boundary validated first,
F-34.3-017), readOnly derives a read-only reference to the same storage and is not reversible,
and a write through a read-only reference fails with OwnershipError before touching contents.
Possession is the authority: I pass every boundary keeping my mode (F-34.3-147), a SafeCallable
may capture me (E-33.6-11), and reflection reaches my two slots only, never a cell (basicAt:
fails with OwnershipError). I replace the SharedRef of ADR-002: a shared storage has no region.
Created by SharedStorageControl >> readWrite and readOnly and by SharedStorage class >>
size:initial:; the protocol (at: at:put: readOnly size isReadOnly) arrives with the M2 corpus
stream (ADR-011 H.2)."
Class {
	#name : #SharedReference,
	#superclass : #IdentityObject,
	#category : 'Kernel-Shared'
}

{ #category : #'instance creation' }
SharedReference class >> new [
	"References are derived from a SharedStorageControl or answered by SharedStorage class >> size:initial:, never created directly."
	^ self shouldNotImplement
]
