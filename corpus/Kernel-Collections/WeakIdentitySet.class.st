"I am an unordered collection of distinct identity objects, each held weakly (ADR-023 A; spec
§28.4): an element that nothing outside me reaches may vanish at any collection, and I no longer
include it from then on. Members are distinct by identity (== and identityHash, which is
definitive from allocation and survives every relocation, §2.2, so I never rehash after a
collection).

Entries (A.3; the owner's decision D47). An element is an identity object of any region or kind —
a process's or an actor's object, a region-0 object, a class, a protocol object such as an
ActorReference or a SharedReference. nil cannot be an element, and a value is refused: add: and
withAll: signal InvalidArgument before any change for nil, an immediate, true, false, a String, a
Symbol or any other value, one that embeds identity objects included (add the identity object
itself), since a value has no allocation lifetime to end (§1.2). A lookup takes any object and
answers as for one never added: includes: answers false and remove:ifAbsent: evaluates its block
for nil and every value.

The contract (A.4), final whatever the runtime does:
1. An element that something else reaches — a temporary, a field, a frame of any process, a
   message, a queue, an undo log — is never lost: membership changes only by the program's own
   add:, remove: and removeAll.
2. An element nothing else reaches may vanish at any collection, and any allocation may start one,
   without a message to me: includes: answers false for it from then on, and it never returns. When,
   and whether, a given collection clears it is not promised.
3. do: supplies each live element once, the block's argument holding it for that evaluation; size
   and isEmpty count the live elements when they are asked, by a pass over my slots (O(capacity)),
   and an element counted may vanish at any later collection.
4. Derived collections are strong snapshots: collect:, select: and reject: answer IdentitySets (my
   species), asArray an Array and asIdentitySet an IdentitySet; only copy answers a WeakIdentitySet,
   weak like me — and deepCopy, rebuilt by adding the deep copies of my elements (D174 (3); slice
   WS-L1a), each placed by its own identity hash: a copied element is held weakly there too, so one
   that nothing else reaches, the rest of the copied graph included, may vanish at any collection.
5. Nothing is finalized: no message is sent to or about an element when it vanishes (Companion
   §1.4).
6. Effects (§30.1): add:, remove:ifAbsent: and removeAll are managed writes, includes:, do:, size
   and isEmpty managed reads of owned storage, never pure or immutable reads, so no restricted
   Level 0 attempt reads me (ADR-023 C.4).
My do: is ADR-010's weak tier (A.5): an immutable read of the receiver in that record's sense,
repeatable for the elements something else holds.

What the runtime does is no promise, and no code may rely on it. Since slice WS-W2.1 my
WeakArray is of the heap's weak format and the collector's weak policy treats it by the region it
lives in — mine when I made or grew it (ADR-023 B.2): in a process's or an actor's region a
collection clears the slot of an element nothing else reaches, which then reads as a tombstone, so
that I no longer include the element; in region 0 and in a shared region, in lent storage and while
my owner is inside a transaction attempt, M8's runtime holds every element strongly for that
collection (C.2, C.3). My empty marker is never cleared: my class variable holds it. In the first
step, W1, every element was held strongly.

Representation (A.7). Open addressing over a WeakArray, probed linearly from identityHash \\
capacity. A slot holds an element, nil — a tombstone: an element removed, or cleared by a
collection — or the empty marker, a private object (an instance of mine without slots) that my
class-side initialize binds at boot to the class variable Empty: held strongly there, sealed, and
never by a WeakArray alone, which would lose it at a collection and with it the end of every probe.
A probe passes tombstones and the elements it does not seek and stops at its element or at the
marker; an insertion takes the first tombstone it passed, else the empty slot. tally counts the
slots that are not empty — elements and tombstones, an upper bound on the live elements that
neither a removal nor a clear lowers —, and when it passes three quarters of the capacity I rehash
into a fresh WeakArray, dropping the tombstones: of twice the capacity when more than half of the
slots held live elements, of the same capacity otherwise. So at least a quarter of my slots stay
empty and every probe ends. I am an ordinary owned collection and may be subclassed."
Class {
	#name : #WeakIdentitySet,
	#superclass : #Collection,
	#instVars : [ 'slots', 'tally' ],
	#classVars : [ 'Empty' ],
	#category : 'Kernel-Collections'
}

{ #category : #'class initialization' }
WeakIdentitySet class >> initialize [
	"Boot phase (ADR-014 §1): the empty marker, a region-0 object nothing else is — an instance of
	mine without slots, never answered to a caller (ADR-023 A.7)."
	Empty := self basicNew setCapacity: 0
]

{ #category : #'instance creation' }
WeakIdentitySet class >> new [
	^ self new: 8
]

{ #category : #'instance creation' }
WeakIdentitySet class >> new: capacity [
	"An empty set with room for about capacity elements before it grows. An Error before the marker
	exists: Smalltalk bootstrapClasses initialises Kernel-Collections before the packages that
	require it, so only a class-side initialize run out of that order meets it."
	Empty isNil ifTrue: [ ^ self error: 'WeakIdentitySet new: before WeakIdentitySet initialize ran' ].
	^ self basicNew setCapacity: (capacity max: 4) * 2
]

{ #category : #initialization }
WeakIdentitySet >> setCapacity: capacity [
	"A fresh table of capacity empty slots (ADR-023 A.7)."
	slots := WeakArray new: capacity.
	1 to: capacity do: [ :index | slots at: index put: Empty ].
	tally := 0
]

{ #category : #adding }
WeakIdentitySet >> add: anObject [
	"Include anObject, an identity object, and answer it; adding an element already present changes
	nothing. nil and every value are refused with InvalidArgument before any change (ADR-023 A.3,
	D47). A managed write."
	| index slot |
	anObject isNil ifTrue: [ ^ InvalidArgument signal: 'nil cannot be an element of a ' , self class name ].
	anObject isValue ifTrue: [ ^ self refuseValue: anObject ].
	index := self scanFor: anObject.
	slot := slots at: index.
	slot == anObject ifTrue: [ ^ anObject ].
	slots at: index put: anObject.
	slot == Empty ifTrue: [
		tally := tally + 1.
		self fullCheck ].
	^ anObject
]

{ #category : #removing }
WeakIdentitySet >> remove: anObject ifAbsent: aBlock [
	"Exclude anObject and answer it, or answer aBlock's value when it is not an element — nil and a
	value never are. Its slot becomes a tombstone (ADR-023 A.7). A managed write."
	| index |
	anObject isValue ifTrue: [ ^ aBlock value ].
	index := self scanFor: anObject.
	(slots at: index) == anObject ifFalse: [ ^ aBlock value ].
	slots at: index put: nil.
	^ anObject
]

{ #category : #removing }
WeakIdentitySet >> removeAll [
	"Exclude every element; the capacity stays. A managed write."
	self setCapacity: slots size
]

{ #category : #testing }
WeakIdentitySet >> includes: anObject [
	"Whether anObject itself (==) is a live element; false for nil and every value. A managed read."
	anObject isValue ifTrue: [ ^ false ].
	^ (slots at: (self scanFor: anObject)) == anObject
]

{ #category : #testing }
WeakIdentitySet >> isEmpty [
	"Whether no live element remains, now (ADR-023 A.4 item 3): a pass that stops at the first."
	self do: [ :each | ^ false ].
	^ true
]

{ #category : #enumerating }
WeakIdentitySet >> do: aBlock [
	"Evaluate aBlock with each live element once, in slot order, the argument holding the element
	for that evaluation (ADR-023 A.4 item 3). A managed read; ADR-010's weak tier."
	slots do: [ :each | (each notNil and: [ each ~~ Empty ]) ifTrue: [ aBlock value: each ] ]
]

{ #category : #converting }
WeakIdentitySet >> asArray [
	"A strong snapshot of the live elements (ADR-023 A.4 item 4), gathered in one enumeration, so
	that an element vanishing between a count and a copy leaves no hole."
	| elements |
	elements := OrderedCollection new.
	self do: [ :each | elements add: each ].
	^ elements asArray
]

{ #category : #accessing }
WeakIdentitySet >> species [
	"Derived collections are strong snapshots (ADR-023 A.4 item 4): collect:, select: and reject:
	answer IdentitySets; copy alone answers a WeakIdentitySet."
	^ IdentitySet
]

{ #category : #copying }
WeakIdentitySet >> postCopy [
	"A copy is weak like me and has a WeakArray of its own (ADR-023 A.4 item 4), a shallow copy —
	a WeakArray's copy is its shallow copy —, made inside the copy's transaction when I am shared
	(atomicCopy)."
	slots := slots shallowCopy
]

{ #category : #copying }
WeakIdentitySet >> deepCopyInto: copies [
	"A WeakIdentitySet recorded in copies before my elements are visited, holding the deep copy of
	each live element added afresh (D174 (3); slice WS-L1a): a copied element has an identity hash
	of its own, so a slot-by-slot copy would leave it where a probe for it never looks. The copied
	elements are held weakly, as mine are; copies holds them until the deep copy is done."
	| copy |
	copy := self shallowCopy.
	copies at: self put: copy.
	copy setCapacity: slots size.
	self do: [ :each | copy add: (each deepCopyIn: copies) ].
	^ copy
]

{ #category : #copying }
WeakIdentitySet >> deepCopySnapshotIn: copies [
	"I am a shared set's snapshot (atomicCopy), my WeakArray my own (postCopy): kept as I am when
	each element is its own deep copy, else rebuilt from their deep copies, each placed by its own
	identity hash, and when the caller does not own my WeakArray (HashedCollection >>
	deepCopySnapshotIn:; slice WS-K72, D178)."
	| source |
	(slots isOwnedByCaller and: [ self allSatisfy: [ :each | (each deepCopyIn: copies) == each ] ])
		ifTrue: [ ^ self ].
	source := self shallowCopy.
	self setCapacity: slots size.
	source do: [ :each | self add: (each deepCopyIn: copies) ]
]

{ #category : #private }
WeakIdentitySet >> scanFor: anObject [
	"The index of the slot holding anObject, else of the slot an insertion of anObject takes: the
	first tombstone the probe passed, else the empty slot it stopped at (ADR-023 A.7). At least a
	quarter of the slots are empty, so the probe ends within the capacity."
	| capacity start var index var tombstone |
	capacity := slots size.
	start := anObject identityHash \\ capacity + 1.
	index := start.
	tombstone := 0.
	[
		| slot |
		slot := slots at: index.
		slot == anObject ifTrue: [ ^ index ].
		slot == Empty ifTrue: [ ^ tombstone = 0 ifTrue: [ index ] ifFalse: [ tombstone ] ].
		(slot isNil and: [ tombstone = 0 ]) ifTrue: [ tombstone := index ].
		index := index \\ capacity + 1.
		index = start ] whileFalse.
	tombstone = 0 ifFalse: [ ^ tombstone ].
	^ self error: 'weak hash table is full'
]

{ #category : #private }
WeakIdentitySet >> fullCheck [
	"Rehash once more than three quarters of the slots are not empty (ADR-023 A.7)."
	tally * 4 > (slots size * 3) ifTrue: [ self rehash ]
]

{ #category : #private }
WeakIdentitySet >> rehash [
	"Re-insert the live elements into a fresh WeakArray, dropping the tombstones: of twice the
	capacity when more than half of the slots hold live elements, of the same capacity otherwise
	(ADR-023 A.7). The old table is an immutable local; each element is held by the block's
	argument while it is stored again."
	| old var live |
	old := slots.
	live := 0.
	old do: [ :each | (each notNil and: [ each ~~ Empty ]) ifTrue: [ live := live + 1 ] ].
	self setCapacity: (live * 2 > old size ifTrue: [ old size * 2 ] ifFalse: [ old size ]).
	old do: [ :each | (each notNil and: [ each ~~ Empty ]) ifTrue: [ self storeElement: each ] ]
]

{ #category : #private }
WeakIdentitySet >> storeElement: anObject [
	"Insert anObject, known to be absent, into a table without tombstones (a rehash's)."
	slots at: (self scanFor: anObject) put: anObject.
	tally := tally + 1
]

{ #category : #private }
WeakIdentitySet >> refuseValue: aValue [
	"A value is refused at the store (ADR-023 A.3, the owner's decision D47)."
	^ InvalidArgument signal: self class name , ' refuses a value (an instance of ' , aValue class name , '): a value has no lifetime to end (ADR-023 A.3, D47)'
]
