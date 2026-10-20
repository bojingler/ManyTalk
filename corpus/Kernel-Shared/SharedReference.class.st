"I am a bearer capability for the cells of one SharedStorage (spec §4.14.3; ADR-011 C.2, E):
my two runtime-protected slots name the storage and my mode (#readWrite or #readOnly;
mt_core::layout::shared_reference). at: and at:put: are the versioned-cell protocol (1-based;
SubscriptOutOfBounds before any cell access; the stored value boundary validated first,
F-34.3-017), readOnly derives a read-only reference to the same storage and is not reversible,
and a write through a read-only reference fails with OwnershipError before touching contents.
While a borrow of the storage suspends an access — an exclusive one everyone's but its holder's, a
read-only one every write —, at: and at:put: signal AccessSuspended before touching contents, the
OwnershipError of authority present but suspended (§4.14.2, §4.15.6; ADR-019 I.1).
Possession is the authority: I pass every boundary keeping my mode (F-34.3-147), a SafeCallable
may capture me (E-33.6-11), and reflection reaches my two slots only, never a cell (basicAt:
fails with OwnershipError). I replace the SharedRef of ADR-002: a shared storage has no region.
Created by SharedStorageControl >> readWrite and readOnly and by SharedStorage class >>
size:initial:. Each at: and at:put: is one linearizable event; a compound operation over several
cells is unsynchronised until atomic: (M5), so protocols over me state their discipline
(SharedDictionary: one writer; SharedQueue: one producer and one consumer)."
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

{ #category : #accessing }
SharedReference >> at: index [
	"The value of cell index (1-based): one linearizable read of the versioned cell."
	<primitive: #sharedAt>
	^ SubscriptOutOfBounds signalFor: index
]

{ #category : #accessing }
SharedReference >> at: index put: anObject [
	"Store anObject into cell index (1-based) and answer it. A read-only reference fails with
	OwnershipError before anything is inspected; an index outside 1..size fails with
	SubscriptOutOfBounds; a value that is not admissible for repeated sharing — a process-owned
	identity object, an ordinary block, an owner-bound capability — fails with BoundaryViolation
	before the cell is touched (F-34.3-017); a borrow that suspends the write signals
	AccessSuspended (ADR-019 I.1). The cell is unchanged after any failure."
	<primitive: #sharedAtPut>
	self isReadOnly ifTrue: [ ^ OwnershipError signal: 'the shared reference is read-only' ].
	(index isInteger and: [ index between: 1 and: self size ]) ifFalse: [ ^ SubscriptOutOfBounds signalFor: index ].
	^ BoundaryViolation signal: 'the value is not admissible for repeated sharing: only values, shared objects and protocol objects may be stored'
]

{ #category : #'waiting access' }
SharedReference >> awaitAt: index [
	"The value of cell index (1-based), as at: reads it, but waiting while a live ordinary grant
	suspends the read instead of signalling AccessSuspended (spec §4.14.2; ADR-019 I.2): the
	waiting accesses to one storage proceed in the order they began waiting, and each
	revalidates when woken. AccessSuspended at once when the waiter or a structured ancestor
	holds the suspending grant; inside a transaction the transaction's rules apply (I.3)."
	<primitive: #sharedAwaitAt>
	^ self error: 'SharedReference >> awaitAt: is not available yet (primitive #sharedAwaitAt, ADR-019 I.2; WS-A9.2)'
]

{ #category : #'waiting access' }
SharedReference >> awaitAt: index put: anObject [
	"Store anObject into cell index (1-based) as at:put: does — the same checks in the same order
	—, but waiting while a live ordinary grant suspends the write (spec §4.14.2; ADR-019 I.2).
	Cancellation while waiting leaves the cell unchanged (F-34.3-218)."
	<primitive: #sharedAwaitAtPut>
	^ self error: 'SharedReference >> awaitAt:put: is not available yet (primitive #sharedAwaitAtPut, ADR-019 I.2; WS-A9.2)'
]

{ #category : #accessing }
SharedReference >> size [
	"The number of cells."
	<primitive: #sharedSize>
	self primitiveFailed
]

{ #category : #accessing }
SharedReference >> mode [
	"#readWrite or #readOnly."
	<primitive: #sharedMode>
	self primitiveFailed
]

{ #category : #converting }
SharedReference >> readOnly [
	"A read-only reference to the same storage (§4.14.3). Not reversible: nothing derives a
	read-write reference from a read-only one."
	<primitive: #sharedReadOnly>
	self primitiveFailed
]

{ #category : #testing }
SharedReference >> isReadOnly [
	^ self mode == #readOnly
]

{ #category : #testing }
SharedReference >> isReadWrite [
	^ self mode == #readWrite
]

{ #category : #printing }
SharedReference >> printOn: aStream [
	aStream nextPutAll: 'a SharedReference('; print: self size; space; nextPutAll: self mode; nextPut: $)
]
