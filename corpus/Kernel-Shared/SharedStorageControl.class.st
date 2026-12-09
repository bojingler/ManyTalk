"I am the owner-bound management capability of a SharedStorage (spec §4.14; ADR-011 C.2,
C.5): answered by SharedStorage class >> managedSize:initial: to the creating principal, I
derive the bearer references — readWrite and readOnly (sharedControlReference) — for that
principal alone and fail with OwnershipError for anyone else. Copying a reference to me does not
change my principal, and I never cross a boundary (rejected, like RegionControl). My slots — the
storage and the principal — are runtime-protected (mt_core::layout::shared_storage_control).

Copying (slice WS-K72, D178): copy is refused (shouldNotImplement) — one control manages its
storage for one principal —, and deepCopy answers me (D174 (3))."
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

{ #category : #accessing }
SharedStorageControl >> readWrite [
	"A read-write reference to the storage; principal only."
	<primitive: #sharedControlReference>
	^ OwnershipError signal: 'only the principal of the storage derives its references'
]

{ #category : #accessing }
SharedStorageControl >> readOnly [
	"A read-only reference to the storage; principal only."
	<primitive: #sharedControlReference>
	^ OwnershipError signal: 'only the principal of the storage derives its references'
]

{ #category : #printing }
SharedStorageControl >> printOn: aStream [
	aStream nextPutAll: 'a SharedStorageControl'
]

{ #category : #borrowing }
SharedStorageControl >> footprint [
	"A fresh FootprintDescriptor of kind #sharedStorage covering every cell (spec §4.14.1,
	§4.15.2; ADR-018 B.5), for the principal only (OwnershipError): only the manager may lend it.
	Its target is a read-only SharedReference to the storage, its region nil; like every
	descriptor it grants nothing. While a read-only borrow of it lives, every write through any
	SharedReference fails with OwnershipError and reads proceed; while an exclusive one lives,
	only its holder reaches the cells — the manager included, every other access fails with
	OwnershipError — and its return leaves every cell at a higher version."
	<primitive: #sharedStorageFootprint>
	^ OwnershipError signal: 'only the manager of a shared storage may lend it'
]

{ #category : #copying }
SharedStorageControl >> copy [
	"Refused (slice WS-K72, D178): a copy of me has no meaning — one control manages its storage
	for one principal; the principal derives its references from me."
	^ self shouldNotImplement
]

{ #category : #copying }
SharedStorageControl >> deepCopyInto: copies [
	"A protocol object: my own deep copy (D174 (3)), where copy is refused."
	^ self
]

{ #category : #copying }
SharedStorageControl >> deepCopiesBySnapshot [
	"I am my own deep copy (deepCopyInto:), whoever may write me: deepCopy answers me as myself and
	never reads me (IdentityObject >> deepCopiesBySnapshot; D174 (3), D180)."
	^ false
]
