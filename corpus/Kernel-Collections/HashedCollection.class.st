"I am the abstract superclass of the open-addressing hash tables Set and Dictionary. Slots are
probed linearly from hashOf: anObject \\ capacity; the capacity doubles when the table is more
than three quarters full. Subclasses say what a slot holds (an element or an Association) and
the identity variants redefine hashOf: and keysMatch:with: to use identityHash and ==. Hashing
values uses their protected semantic hash (spec §1.7.5), which is definitive and stable, so a
value never has to be rehashed after insertion."
Class {
	#name : #HashedCollection,
	#superclass : #Collection,
	#instVars : [ 'array', 'tally' ],
	#category : 'Kernel-Collections'
}

{ #category : #'instance creation' }
HashedCollection class >> new [
	^ self new: 8
]

{ #category : #'instance creation' }
HashedCollection class >> new: capacity [
	^ self basicNew setCapacity: (capacity max: 4) * 2
]

{ #category : #initialization }
HashedCollection >> setCapacity: capacity [
	array := Array new: capacity.
	tally := 0
]

{ #category : #accessing }
HashedCollection >> size [
	^ tally
]

{ #category : #private }
HashedCollection >> hashOf: anObject [
	^ anObject hash
]

{ #category : #private }
HashedCollection >> keysMatch: anObject with: anotherObject [
	^ anObject = anotherObject
]

{ #category : #private }
HashedCollection >> keyOfSlot: slotContents [
	"The key that identifies a stored slot."
	self subclassResponsibility
]

{ #category : #private }
HashedCollection >> scanFor: aKey [
	"The index of the slot holding aKey, or of the empty slot where it would go."
	| capacity var index start |
	capacity := array size.
	start := (self hashOf: aKey) \\ capacity + 1.
	index := start.
	[
		| slot |
		slot := array at: index.
		(slot isNil or: [ self keysMatch: (self keyOfSlot: slot) with: aKey ]) ifTrue: [ ^ index ].
		index := index \\ capacity + 1.
		index = start ] whileFalse.
	^ self error: 'hash table is full'
]

{ #category : #private }
HashedCollection >> fullCheck [
	tally * 4 > (array size * 3) ifTrue: [ self growTo: array size * 2 ]
]

{ #category : #private }
HashedCollection >> growTo: capacity [
	"Rehash every slot into a fresh table of the given capacity. The old table is an immutable
	local (a binding block, ADR-004): bound once, never reassigned while it is rehashed."
	[ :old |
		self setCapacity: capacity.
		old do: [ :slot | slot ifNotNil: [ self storeSlot: slot ] ] ] value: array
]

{ #category : #private }
HashedCollection >> storeSlot: slotContents [
	"Re-insert slotContents (taken from an old table) into the current one."
	array at: (self scanFor: (self keyOfSlot: slotContents)) put: slotContents.
	tally := tally + 1
]

{ #category : #private }
HashedCollection >> removeSlotAt: index [
	"Empty the slot and re-insert the following members of its probe chain."
	| var next var slot |
	array at: index put: nil.
	tally := tally - 1.
	next := index \\ array size + 1.
	[ (slot := array at: next) isNil ] whileFalse: [
		array at: next put: nil.
		tally := tally - 1.
		self storeSlot: slot.
		next := next \\ array size + 1 ]
]

{ #category : #hashing }
HashedCollection >> rehash [
	"Place every member again by its hash (ANSI): needed only after an identity object's
	additional equality changed what its hash answers; a value's hash never changes (spec §1.7.5)."
	self growTo: array size
]

{ #category : #removing }
HashedCollection >> removeAll [
	self setCapacity: array size
]

{ #category : #copying }
HashedCollection >> postCopy [
	"The copy's own array: a shallow copy, an Array's copy being its shallow copy; the receiver's
	copy already made it inside its transaction when the receiver is shared (atomicCopy)."
	array := array shallowCopy
]

{ #category : #copying }
HashedCollection >> deepCopyInto: copies [
	"A new collection recorded in copies before my members are visited, holding their deep
	copies, each placed by its own hash (a copied identity object hashes as itself, D174 (3))."
	| copy |
	copy := self shallowCopy.
	copies at: self put: copy.
	copy setCapacity: array size.
	self deepCopyMembersInto: copy in: copies.
	^ copy
]

{ #category : #copying }
HashedCollection >> deepCopyMembersInto: aCollection in: copies [
	self subclassResponsibility
]

{ #category : #copying }
HashedCollection >> deepCopySnapshotIn: copies [
	"I am a shared collection's snapshot (atomicCopy) or a part of one, my array my own (postCopy).
	A shared collection holds no object of the caller's but a protocol object, which answers itself
	(J.4, D174 (3)), so each member is mostly its own deep copy, and I am kept as I am. When one is
	not — the shared receiver itself, whose copy I am, or what a class of its own answers —, I am
	rebuilt from my members' deep copies, each placed by its own hash, as deepCopyInto: builds a
	copy (slice WS-K72, D178) — and so I am when the caller does not own my array, the original's
	kept by a subclass's postCopy that did not send super's (OrderedCollection >>
	deepCopySnapshotIn:): the rebuilt one is a new array, nothing is written into the old one."
	| source |
	(array isOwnedByCaller and: [ self keepsMembersInDeepCopy: copies ]) ifTrue: [ ^ self ].
	source := self shallowCopy.
	self setCapacity: array size.
	source deepCopyMembersInto: self in: copies
]

{ #category : #copying }
HashedCollection >> keepsMembersInDeepCopy: copies [
	"Whether each of my members is its own deep copy; deepCopyIn: records its answers, so a member
	asked again is not copied again."
	self do: [ :each | (each deepCopyIn: copies) == each ifFalse: [ ^ false ] ].
	^ true
]
