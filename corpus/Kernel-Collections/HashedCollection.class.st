"I am the abstract superclass of the open-addressing hash tables Set and Dictionary. Slots are
probed linearly from hashOf: anObject \\ capacity; the capacity doubles when the table is more
than three quarters full. Subclasses say what a slot holds (an element or an Association) and
the identity variants redefine hashOf: and keysMatch:with: to use identityHash and ==. Hashing
values uses their protected semantic hash (spec §1.7.5), which is definitive and stable, so a
value never has to be rehashed after insertion.

One walk. Every enumeration of mine, my subclasses', the weak collections' and SharedDictionary's
takes its order from my class side's slotsOf:do: and none reads a table on its own: the slots
ascending up to 64 of them, in seven lanes above (1, 8, 15 …, then 2, 9, 16 …), so that a
collection filled from another, by addAll: or by a program's own loop, takes the entries spread
over its own table instead of in one run (docs/maintain/archive/size-sensitivity-audit.md, F25). The order follows
from the entries' hashes, the number of slots and the collection's history, never from an address
or the time; no program may rely on it: §11.2, 'For unordered collections, the chosen enumeration
order need not be reproducible.' The parallel and transactional operations establish their input
positions from it before the first callback (§11.2), and their children use that established order
(§20.2): a mapping's results stand where do: supplied their elements, under every executor.

A block that changes the collection it is walked on: at:put: under a present key moves nothing;
what add: or at:put: adds may make the table grow, and the walk goes on over the one it began
on, supplying each entry that stayed there once. A removal moves entries after it in their run,
so that a walk under way misses some that stay and supplies others twice. A block that removes
every second entry it is given misses a quarter to a third of those that stay in a table three
quarters full, as it always has, and above 64 slots meets up to one in a hundred of the table's
entries again. A block that removes other entries disturbs, above 64 slots, the runs of the
whole table, which the lanes pass seven times: it misses two to three in a hundred of such a
table's entries though they stay, and meets as many again, where the ascending walk disturbed
one or two entries in all. Every walk ends. To remove while enumerating, enumerate a copy, or
collect first and remove after."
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

{ #category : #enumerating }
HashedCollection class >> slotsOf: anArray do: aBlock [
	"The one walk over the slots of a hash table — my subclasses' (slotsDo:), the weak collections'
	and SharedDictionary's buckets —: aBlock with what each slot of anArray holds, nil included,
	every slot once. Up to 64 slots in ascending order; a larger table in seven lanes, slots 1, 8,
	15 and so on, then 2, 9, 16 and so on, up to 7, 14, 21. The slots' order is the order of the
	hashes' remainders, which place an entry in every other table too: a table that took the
	entries in ascending order would fill from its start, in one run that every probe walks
	(docs/maintain/archive/size-sensitivity-audit.md, F25, which also says why seven). The number of slots is read
	once and each lane ends at it, so the walk ends whatever aBlock does to the table."
	| size var index |
	size := anArray size.
	size <= 64 ifTrue: [ ^ anArray do: aBlock ].
	1 to: 7 do: [ :lane |
		index := lane.
		[ index <= size ] whileTrue: [
			aBlock value: (anArray at: index).
			index := index + 7 ] ]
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
HashedCollection >> slotsDo: aBlock [
	"aBlock with what each occupied slot holds, in the order of the one walk (class side,
	slotsOf:do:), from which every enumeration of mine takes its order."
	HashedCollection slotsOf: array do: [ :slot | slot ifNotNil: [ aBlock value: slot ] ]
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
	copies, each placed by its own hash (a copied identity object hashes as itself, D174 (3)),
	each asked of copies (deepCopyMembersInto:in:). A subclass's own named slots are copied as
	slots (deepCopyNamedSlotsAfter:in:)."
	| copy |
	copy := self shallowCopy.
	copies at: self put: copy.
	copy setCapacity: array size.
	copy deepCopyNamedSlotsAfter: HashedCollection in: copies.
	self deepCopyMembersInto: copy in: copies.
	^ copy
]

{ #category : #copying }
HashedCollection >> deepCopyMembersInto: aCollection in: copies [
	self subclassResponsibility
]
