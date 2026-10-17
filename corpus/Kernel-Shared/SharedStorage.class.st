"I am fixed-size managed shared storage (spec §4.14; ADR-011 C.2, E): a runtime-protected
storage object with a state word (read-only grant count, exclusive-active and pending-external
bits), the managing principal, the cell count and — invisible to every application — 2·size
indexed words, each cell a value and its version word (orec), so that every read and write is
one linearizable event (§3.3) and partial publication is never observed (§3.4). There is no
application-visible backing reference (§4.14.1, §28.2): cells are reached only through the
shared* primitives on a SharedReference, which are therefore the one access barrier of these
locations (ADR-006 hook 1; mt_core::layout::shared_storage_object). Every stored value is
boundary validated for repeated sharing before the cell is touched (BoundaryViolation,
F-34.3-017): identity objects of a process are rejected; values and protocol objects pass. A
failed write leaves the cell unchanged (§4.14.2).

Creation: SharedStorage class >> managedSize:initial: answers the owner-bound
SharedStorageControl of a storage whose cells all hold the validated initial value;
size:initial: answers its read-write reference (sharedStorageCreate). Compound operations over
several cells are unsynchronised until atomic: (M5); SharedDictionary (one writer by convention)
and SharedQueue (one producer, one consumer, by construction) state their disciplines. The
protocol arrives with the M2 corpus stream (ADR-011 H.2)."
Class {
	#name : #SharedStorage,
	#superclass : #IdentityObject,
	#category : 'Kernel-Shared'
}

{ #category : #'instance creation' }
SharedStorage class >> new [
	"Storage is created by managedSize:initial: and size:initial: (the sharedStorageCreate primitive), never by new."
	^ self shouldNotImplement
]
