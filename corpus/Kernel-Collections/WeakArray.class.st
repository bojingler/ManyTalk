"I am the fixed-size array whose slots hold their referents weakly (ADR-023 A; spec §28.4): a
referent that nothing outside me reaches may vanish at any collection, its slot then reading nil,
as if nil had been written there — an array has positions, not a history. A single weak cell is
WeakArray with: anObject, read with first.

Entries (A.3). A slot holds an identity object of any region or kind — a process's or an actor's
object, a region-0 object, a class, a protocol object such as an ActorReference or a
SharedReference — or nil. A value is refused at the store: at:put:, with:... and withAll: signal
InvalidArgument before any change for an immediate, true, false, a String, a Symbol or any other
value, one that embeds identity objects included (store the identity object itself), since a value
has no allocation lifetime to end (§1.2; the owner's decision D47). nil is stored and empties the
slot. A lookup takes any object: includes:, indexOf: and indexOf:ifAbsent: compare by identity
(==), so a value other than nil is never found.

The contract (A.4), final whatever the runtime does:
1. A referent that something else reaches — a temporary, a field, a frame of any process, a
   message, a queue, an undo log — is never lost: a slot changes only by the program's own stores.
2. A referent nothing else reaches may vanish at any collection, and any allocation may start one,
   without a message to me: its slot reads nil from then on and never returns to it. When, and
   whether, a given collection clears it is not promised.
3. do: supplies every slot in order, nil included, the block's argument holding the referent for
   that evaluation; size is the number of slots, fixed at creation.
4. Derived collections are strong snapshots of my species, Array: collect:, select:, reject:,
   copyFrom:to:, the concatenation (,) and asArray answer Arrays; only copy answers a WeakArray,
   weak like me.
5. Nothing is finalized: no message is sent to or about a referent when it vanishes (Companion
   §1.4); an object that owns an external resource is closed by its own lifecycle protocol
   (ensure:, an explicit close).
6. Effects (§30.1): at:, includes: and do: are managed reads of owned storage and at:put: a managed
   write, never pure or immutable reads, so no restricted Level 0 attempt reads me (ADR-023 C.4).
My do: is ADR-010's weak tier (A.5): an immutable read of the receiver in that record's sense,
repeatable for the referents something else holds.

What the runtime does is no promise, and no code may rely on it: in the first step, W1, I am an
ordinary pointer object of #type #variable and every slot holds its referent strongly; from the
collector's weak policy on (slice WS-W2.1, #type #weak) my slots clear, except where M8's runtime
holds strongly — in region 0 and shared regions, in lent storage, while my owner is inside a
transaction (ADR-023 B.2, C.2, C.3). I am an ordinary identity object of the region I am allocated
in, read and written through the access barrier, and I cross a boundary as any process-owned
object does (C.1).

I take no subclass in M8: every reader refuses a class whose superclass is WeakArray (A.6), whose
shape it would not follow when mine turns #weak. A structure that needs strong state beside weak
slots keeps a WeakArray in an instance variable, as WeakIdentitySet does."
Class {
	#name : #WeakArray,
	#superclass : #ArrayedCollection,
	#type : #variable,
	#category : 'Kernel-Collections'
}

{ #category : #accessing }
WeakArray >> at: index [
	"The referent of slot index, or nil: never written, written nil, or cleared (ADR-023 A.4 item
	2). A managed read."
	^ self basicAt: index
]

{ #category : #accessing }
WeakArray >> at: index put: anObject [
	"Store anObject, an identity object or nil, into slot index and answer it; a value is refused
	with InvalidArgument before any change (ADR-023 A.3, D47). A managed write."
	(anObject notNil and: [ anObject isValue ]) ifTrue: [ ^ self refuseValue: anObject ].
	^ self basicAt: index put: anObject
]

{ #category : #accessing }
WeakArray >> indexOf: anObject ifAbsent: aBlock [
	"The first index whose slot holds anObject itself (==; ADR-023 A.3), or aBlock's value: a value
	other than nil is never found. includes: and indexOf: answer through me. A managed read."
	1 to: self size do: [ :index | (self at: index) == anObject ifTrue: [ ^ index ] ].
	^ aBlock value
]

{ #category : #accessing }
WeakArray >> species [
	"Derived collections are strong snapshots (ADR-023 A.4 item 4): collect:, select:, reject:,
	copyFrom:to: and , answer Arrays; copy alone answers a WeakArray."
	^ Array
]

{ #category : #private }
WeakArray >> refuseValue: aValue [
	"A value is refused at the store (ADR-023 A.3, the owner's decision D47)."
	^ InvalidArgument signal: self class name , ' refuses a value (an instance of ' , aValue class name , '): a value has no lifetime to end (ADR-023 A.3, D47)'
]
