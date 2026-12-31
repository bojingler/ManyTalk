"I am the owner-bound management capability of a SharedStorage (spec §4.14; ADR-011 C.2,
C.5): answered by SharedStorage class >> managedSize:initial: to the creating principal, I
derive the bearer references — readWrite and readOnly (sharedControlReference) — for that
principal alone and fail with OwnershipError for anyone else. My principal is the process that made
the storage or, where a turn of an actor made it, the actor: every turn of it may use me (§4.14.4).
Copying a reference to me does not change my principal, and I never cross a boundary (rejected, like
RegionControl). My slots — the storage, the principal and the registrations — are runtime-protected
(mt_core::layout::shared_storage_control).

I also register ranges of the storage's slots and unregister them, under the rules for the ranges of
an indexed object in a region (§4.14.1, §4.13.3, §4.13.5):

	control := SharedStorage managedSize: 8 initial: 0.
	halves := control registerDisjointRanges: #( #(1 4) #(5 4) ).
	control registeredFootprints size.
	control unregister: halves first.
	halves first isValid.

answers 2 and then false. A storage never changes its size, so nothing but unregister: ends a
registration.

What I lend is the whole storage by my footprint, or a registered range, or a union of ranges. Each
invocation here has a slot of its own, which nobody else reaches until it has ended (AccessSuspended):

	storage := control readWrite.
	slots := control registerDisjointRanges: #( #(1 1) #(2 1) ).
	#(1 2) parallelDo: [ :i | storage at: i put: i ] under: (BorrowRequest exclusiveEach: slots).

A slot that nobody has lent stays reachable for every holder of a reference meanwhile. The same plan
works inside a transaction (§20.13), where another member's slot is an OwnershipError and an access from
outside waits for the slot to come back (§4.16.6).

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
	Its region is nil, and its target a read-only SharedReference to the storage for me and for whoever
	has it lent; like every descriptor it grants nothing, so what others are to read with is readOnly.
	While a read-only borrow of it lives, every write through any SharedReference fails with
	OwnershipError and reads proceed; while an exclusive one lives, only its holder reaches the cells —
	the manager included, every other access fails with OwnershipError — and its return leaves every
	cell at a higher version."
	<primitive: #sharedStorageFootprint>
	^ OwnershipError signal: 'only the manager of a shared storage may lend it'
]

{ #category : #registration }
SharedStorageControl >> registerRangeFrom: first length: count [
	"Register count slots of the storage, from the slot first on, as one range, and answer its
	FootprintDescriptor (§4.14.1, §4.13.3): its kind is #range, its region and its target are nil. An
	empty range is permitted and overlaps nothing (§4.13.4). OwnershipError for anyone but the
	storage's manager, InvalidFootprint for a range outside the storage or over a registered one,
	BorrowConflict while a live borrow covers one of the slots, ResourceExhausted,
	TransactionEffectError in a transaction; nothing is registered then."
	<primitive: #sharedStorageRegisterRange>
	^ InvalidFootprint signal: 'cannot register the range from ', first printString, ' of length ', count printString, ': it must lie within the storage and overlap no registered one'
]

{ #category : #registration }
SharedStorageControl >> registerDisjointRanges: specifications [
	"Register all of the ranges or none; answer an Array of their FootprintDescriptors in the order
	of specifications, an Array with { first. count } for each (§4.14.1, §4.13.3). Fails as
	registerRangeFrom:length: does, and with InvalidFootprint where two of them have a common slot. The
	specifications are read once, with the sender's authority."
	<primitive: #sharedStorageRegisterDisjointRanges>
	^ InvalidFootprint signal: 'cannot register the ranges: each is { first. count } within the storage, and none overlaps another or a registered one'
]

{ #category : #registration }
SharedStorageControl >> unregister: aFootprintDescriptor [
	"End a registration of mine; the slots and their contents stay as they are (§4.14.1, §4.13.5).
	OwnershipError for anyone but the storage's manager, InvalidFootprint for what is no valid
	registration of this storage, BorrowConflict while a live borrow depends on it,
	TransactionEffectError in a transaction."
	<primitive: #sharedStorageUnregister>
	^ InvalidFootprint signal: 'cannot unregister ', aFootprintDescriptor printString
]

{ #category : #registration }
SharedStorageControl >> registeredFootprints [
	"The ranges of the storage that are registered now, as a fresh Array in the order in which they
	were registered: an observation of the storage's manager (OwnershipError for anyone else) that
	grants nothing."
	<primitive: #sharedStorageRegisteredFootprints>
	^ OwnershipError signal: 'only the manager of a shared storage may inspect its registrations'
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
