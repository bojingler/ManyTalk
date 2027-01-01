"I am a bearer capability for the cells of one SharedStorage (spec §4.14.3; ADR-011 C.2, E):
my two runtime-protected slots name the storage and my mode (#readWrite or #readOnly;
mt_core::layout::shared_reference). at: and at:put: are the versioned-cell protocol (1-based;
SubscriptOutOfBounds before any cell access; the stored value boundary validated first,
F-34.3-017), readOnly derives a read-only reference to the same storage and is not reversible,
and a write through a read-only reference fails with OwnershipError before touching contents.
While a borrow of the storage, or of a range that has the cell (§4.14.1), suspends an access — an
exclusive one everyone's but its holder's, a read-only one every write —, at: and at:put: signal
AccessSuspended before touching contents, the OwnershipError of authority present but suspended
(§4.14.2, §4.15.6; ADR-019 I.1). The waiting
forms awaitAt: and awaitAt:put: wait instead (I.2, WS-A9.2): the waiting accesses to one cell
queue in the order they began waiting — an access no borrow suspends never queues, so the order
is among waiters only, and accesses to different cells do not wait for each other —, the wait is a
cancellation point that leaves the access unperformed, and the return of a borrow wakes, for each
cell, the first waiter that no borrow left suspends, which revalidates and performs, or waits again
under a borrow accepted meanwhile; whatever ends a waiting access passes the turn to the next such one
to its cell. So the order holds among those whose wait can end: a holder waiting for the return of
what it lent on is held up by no one who waits for the holder's own return. The wait ends only when
the borrows that suspend it have returned, which an ordinary
borrow does when its holder settles: nothing preempts it, so no progress is promised against a
borrower that never settles (§4.14.2). A waiting access whose suspending borrow is held by the
waiter itself or by one of its structured ancestors signals AccessSuspended at once. While only a
borrow made inside another transaction suspends them, at: and at:put: wait too, in the same queue
(§4.16.6): when it has returned they are performed, or signal AccessSuspended under an ordinary
borrow accepted meanwhile; for that one they never wait. Inside Transaction atomic: a waiting
access follows the transaction's coordination and recovery rules instead of the queue (§4.14.2;
ADR-019 I.3, WS-A9.2b): one no borrow suspends is performed as at: and at:put: perform it there —
read in the transaction's view, written for its commit —; under the same at-once rule it
signals AccessSuspended inside the transaction; otherwise the transaction never waits holding
tentative state: it is rolled back, waits for the borrows' return outside the queue — holding no
place in it, so the accesses that wait in it keep their order — and runs its block again from
the start, once woken, invisibly to the application; a cancellation while it waits ends the
transaction at its entry state. at: and at:put: under a borrow signal AccessSuspended inside a
transaction as outside; one that handles it and makes the access again after the borrow's return
runs again from its start, since no point of the history has both the refusal and the access.
Possession is the authority: I pass every boundary keeping my mode (F-34.3-147), a SafeCallable
may capture me (E-33.6-11), and reflection reaches my two slots only, never a cell (basicAt:
fails with OwnershipError). I replace the SharedRef of ADR-002: a shared storage has no region.
Created by SharedStorageControl >> readWrite and readOnly and by SharedStorage class >>
size:initial:. Each at: and at:put: is one linearizable event; a compound operation over several
cells is atomic only inside Transaction atomic: (M5; ADR-019 D.3-D.5: inside one, at: reads the
transaction's consistent view and at:put: is published by its commit), so protocols over me
state their discipline (SharedDictionary: one writer; SharedQueue: one producer and one
consumer).

Copying (slice WS-K72, D178): copy is refused (shouldNotImplement) — possession is the authority,
so another reference to my storage is me or readOnly, and a copy of the cells is a new storage
(SharedStorage size:initial:, outside a transaction) —, and deepCopy answers me (D174 (3))."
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
	"The value of cell index (1-based), as at: reads it, but waiting while a live ordinary grant —
	an exclusive borrow of the storage held by another execution — suspends the read, instead of
	signalling AccessSuspended (spec §4.14.2; ADR-019 I.2). An index outside 1..size fails with
	SubscriptOutOfBounds first. The waiting accesses to one cell proceed in the order they
	began waiting, those to different cells in any; the wait is a cancellation point, and each
	access revalidates everything when the borrow's return wakes it, waiting again while a grant
	still suspends it. AccessSuspended at once when the waiter itself or one of its structured
	ancestors holds the suspending grant, which cannot return before the waiter settles
	(F-34.3-217). See the class comment for what the wait does not promise and for transactions,
	inside which the transaction itself waits, rolled back, and runs again (ADR-019 I.3)."
	<primitive: #sharedAwaitAt>
	^ SubscriptOutOfBounds signalFor: index
]

{ #category : #'waiting access' }
SharedReference >> awaitAt: index put: anObject [
	"Store anObject into cell index (1-based) and answer it, as at:put: does — a read-only
	reference fails with OwnershipError, then the bounds with SubscriptOutOfBounds, then an
	inadmissible value with BoundaryViolation, all before anything waits —, but waiting while a
	live ordinary grant suspends the write instead of signalling AccessSuspended (spec §4.14.2;
	ADR-019 I.2): any read-only borrow of the storage, or an exclusive one held by another
	execution. Waiting writes to one cell proceed in the order they began waiting, each revalidated
	when woken (F-34.3-216), those to different cells in any; cancellation while waiting leaves the
	cell unchanged and the borrow unaffected (F-34.3-218); AccessSuspended at once when the writer
	or a structured ancestor holds the suspending grant (F-34.3-217). Inside a transaction see the
	class comment (ADR-019 I.3)."
	<primitive: #sharedAwaitAtPut>
	self isReadOnly ifTrue: [ ^ OwnershipError signal: 'the shared reference is read-only' ].
	(index isInteger and: [ index between: 1 and: self size ]) ifFalse: [ ^ SubscriptOutOfBounds signalFor: index ].
	^ BoundaryViolation signal: 'the value is not admissible for repeated sharing: only values, shared objects and protocol objects may be stored'
]

{ #category : #watching }
SharedReference >> watchAt: anIndexOrNil [
	"Register the active process as a watcher of cell anIndexOrNil (1-based), or of every cell for nil (slice WS-K89; ADR-011 B.1 as amended): every later publication of a value into it — an ordinary write, a commit's, a grant holder's, a rollback's — signals the process, raising its event count once the value is visible (Processor eventCount, awaitEventAfter:forMillis:). Registering again changes nothing; unwatchAt: and Processor unwatchAll withdraw it, and the process's end does. Answers the receiver. Look at the cell after this, never before: a value published meanwhile is then seen or signalled. An index outside 1..size signals SubscriptOutOfBounds; outside the scheduler the primitive fails (primitiveFailed); inside a transaction TransactionEffectError."
	<primitive: #sharedWatchCell>
	(anIndexOrNil isNil or: [ anIndexOrNil isInteger and: [ anIndexOrNil between: 1 and: self size ] ])
		ifTrue: [ ^ self primitiveFailed ].
	^ SubscriptOutOfBounds signalFor: anIndexOrNil
]

{ #category : #private }
SharedReference >> privateWatchAt: anIndex [
	"As watchAt:, for a wait inside the library: answers whether the registration is new, so that the wait withdraws its own and leaves one that the program has made."
	<primitive: #sharedWatchCell>
	^ self primitiveFailed
]

{ #category : #watching }
SharedReference >> unwatchAt: anIndexOrNil [
	"Withdraw the active process's registration of cell anIndexOrNil (watchAt:), if any. Answers the receiver. An index outside 1..size signals SubscriptOutOfBounds; outside the scheduler the primitive fails."
	<primitive: #sharedUnwatchCell>
	(anIndexOrNil isNil or: [ anIndexOrNil isInteger and: [ anIndexOrNil between: 1 and: self size ] ])
		ifTrue: [ ^ self primitiveFailed ].
	^ SubscriptOutOfBounds signalFor: anIndexOrNil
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

{ #category : #copying }
SharedReference >> deepCopyInto: copies [
	"A shared reference is a protocol object: its own deep copy (D174 (3))."
	^ self
]

{ #category : #copying }
SharedReference >> deepCopiesBySnapshot [
	"I am my own deep copy (deepCopyInto:), whoever may write me: deepCopy answers me as myself and
	never reads me (IdentityObject >> deepCopiesBySnapshot; D174 (3), D180)."
	^ false
]

{ #category : #copying }
SharedReference >> copy [
	"Refused (slice WS-K72, D178): a copy of me has no meaning — possession is the authority, so
	another reference to my storage is me or my readOnly one, and a copy of my cells is a new
	storage, which SharedStorage size:initial: creates outside a transaction."
	^ self shouldNotImplement
]
