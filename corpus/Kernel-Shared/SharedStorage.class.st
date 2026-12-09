"I am fixed-size managed shared storage (spec §4.14; ADR-011 C.2, E): a runtime-protected
storage object with a state word (read-only grant count, exclusive-active and pending-external
bits), the managing principal, the cell count and — invisible to every application — 2·size
indexed words, each cell a value and its version word (orec), so that every read and write is
one linearizable event (§3.3) and partial publication is never observed (§3.4). There is no
application-visible backing reference (§4.14.1, §28.2): cells are reached only through the
shared* primitives on a SharedReference, which are therefore the one access barrier of these
locations (ADR-006 hook 1; mt_core::layout::shared_storage_object). Every stored value is
boundary validated for repeated sharing before the cell is touched (BoundaryViolation,
F-34.3-017): identity objects of a process are rejected; values, shared objects and protocol
objects (a Future, a SharedReference, a SafeCallable, a class) pass. A failed write leaves the
cell unchanged (§4.14.2).

Creation: SharedStorage class >> managedSize:initial: answers the owner-bound
SharedStorageControl of a storage whose cells all hold the validated initial value;
size:initial: answers its read-write reference (sharedStorageCreate). Discipline (ADR-011 H.2):
one cell access is atomic, a compound operation over several cells only inside Transaction
atomic: (M5); SharedDictionary (one writer by convention) and SharedQueue (one producer, one
consumer, by construction) build on me and state their disciplines in their class comments (M2
corpus stream). Inside a transaction a cell is read in the transaction's consistent view and
written at its commit, which publishes all of its writes at once (ADR-019 D.3-D.5; slice
WS-T1.2); creating a storage there is a TransactionEffectError.

Copying (slice WS-K72, D178): no application holds me, and copy is refused (shouldNotImplement)
should one try; deepCopy answers me (D174 (3))."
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

{ #category : #'instance creation' }
SharedStorage class >> managedSize: count initial: initialValue [
	"The owner-bound SharedStorageControl of a fresh storage of count cells, each holding
	initialValue (validated for repeated sharing, §4.14.2). The references are derived from the
	control by its principal (readWrite, readOnly)."
	<primitive: #sharedStorageCreate>
	(count isInteger and: [ count >= 0 ]) ifFalse: [ ^ InvalidArgument signal: 'the cell count must be a non-negative Integer' ].
	(initialValue boundaryAssessmentFor: #shared mode: #repeatedSharing) == #admissible
		ifFalse: [ ^ BoundaryViolation signal: 'the initial value is not admissible for repeated sharing' ].
	^ ResourceExhausted signal: 'no storage for ', count printString, ' shared cells'
]

{ #category : #'instance creation' }
SharedStorage class >> size: count initial: initialValue [
	"A read-write SharedReference to a fresh storage of count cells holding initialValue; the
	management capability is dropped (§4.14: the minimum protocol)."
	^ (self managedSize: count initial: initialValue) readWrite
]

{ #category : #copying }
SharedStorage >> copy [
	"Refused (slice WS-K72, D178): a copy of me has no meaning — no application holds me — my cells
	are reached through a SharedReference alone —, and a second storage is created by SharedStorage
	size:initial:."
	^ self shouldNotImplement
]

{ #category : #copying }
SharedStorage >> deepCopyInto: copies [
	"A protocol object: my own deep copy (D174 (3)), where copy is refused."
	^ self
]

{ #category : #copying }
SharedStorage >> deepCopiesBySnapshot [
	"I am my own deep copy (deepCopyInto:), whoever may write me: deepCopy answers me as myself and
	never reads me (IdentityObject >> deepCopiesBySnapshot; D174 (3), D180)."
	^ false
]
