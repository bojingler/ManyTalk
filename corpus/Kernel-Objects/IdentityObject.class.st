"I am the root of the identity branch (spec §1). My instances have allocation identity: == is
true exactly for the same object, identityHash is definitive before application code can
observe it (§2.2), and every instance lives in exactly one owned region (§4.3), so access to its
slots passes the access barrier.

Identity classes may define additional equality within the identity branch by overriding = and
hash; this never changes allocation identity. The default = is identity. objectId answers my stable numeric object ID (spec §2.1; ADR-001; ADR-021 D.3, slice WS-A11.1):
assigned when first observed, the same ever after and across collections and a save and restore
of the image; a value, having no allocation identity, has none."
Class {
	#name : #IdentityObject,
	#superclass : #Object,
	#category : 'Kernel-Objects'
}

{ #category : #testing }
IdentityObject >> isValue [
	^ false
]

{ #category : #copying }
IdentityObject >> copy [
	"A shallow copy of me, then postCopy, which copies what my state owns (a collection's array).
	Owned by the caller, or read-only, I cannot change while I am copied, and the copy is made as it
	is. When another execution may write me — I am an object of region 0 or of a shared region
	(basicIsShared) — each of my slots, and then my array's, is one shared access on its own (§3.2,
	§4.14.2), so the copy is made inside Transaction atomic: (atomicCopy; slice WS-K72, D178): one
	consistent view, never a count from one commit and elements from another."
	^ self basicIsShared ifTrue: [ self atomicCopy ] ifFalse: [ self shallowCopy postCopy ]
]

{ #category : #copying }
IdentityObject >> atomicCopy [
	"My shallow copy and its postCopy in one transaction (§16.1, §16.3): my slots and what postCopy
	reads are one view; a commit between two of the reads runs the copy again, so postCopy may run
	more than once and must have no effect but on the copy — every postCopy of the kernel copies an
	array or a collection of the copy's own. Inside the caller's transaction the copy is part of it
	(flattened nesting, §18.1). The copy is the transaction's allocation and outlives its commit in
	the caller's allocation domain, as copy allocates (§4.12.2). copy and deepCopy send me for a
	receiver another execution may write (basicIsShared; slice WS-K72, D178), which then differs
	from an owned receiver's copy:
	- a copy of a collection other executions keep committing to retries until it gets a view, with
	  no bound — no serial mode after repeated retries (ADR-019 B.9);
	- an exception shallowCopy or postCopy lets escape reaches the caller as its reconstruction
	  after the rollback, or as a TransactionFailure when its class declares no escape schema, and
	  is not resumable (§18.2, §18.3);
	- a Notification or Warning they signal stays inside the transaction: a handler of the
	  caller's outside the copy does not receive it (D33);
	- a postCopy's forbidden effect (I/O, a code change) is refused with TransactionEffectError;
	- in a runtime without transaction hooks Transaction atomic: fails, and so does the copy of a
	  region-0 object."
	^ Transaction atomic: [ self shallowCopy postCopy ]
]

{ #category : #copying }
IdentityObject >> deepCopy [
	"See Object >> deepCopy: the receiver is copied as copy would allocate it, whoever owns it; a
	read-only receiver, a literal array, is its own copy, as copy answers it. This is a deep copy's
	one test of basicIsShared (slice WS-K72, D178): only its receiver may be another's to write,
	deepCopyIn: answering every other referent that is not the caller's as itself. Such a
	receiver's deep copy is its atomicCopy, its shallowCopy and postCopy in one transaction — so
	postCopy runs as part of taking the snapshot, again whenever the transaction retries, and must
	change only the copy —, recorded in copies as my copy; what the snapshot holds is then
	deep-copied in place, outside the transaction (deepCopySnapshotInto:). A class with a
	deepCopyInto: of its own after the kernel's copying ones — a protocol object, which answers
	itself — keeps its answer (deepCopiesBySnapshot)."
	| copies |
	self isReadOnly ifTrue: [ ^ self ].
	copies := IdentityDictionary new.
	^ (self basicIsShared and: [ self deepCopiesBySnapshot ])
		ifTrue: [ self deepCopySnapshotInto: copies ]
		ifFalse: [ self deepCopyInto: copies ]
]

{ #category : #copying }
IdentityObject >> deepCopiesBySnapshot [
	"Whether my deep copy, when another execution may write me, is my snapshot: true when the
	deepCopyInto: my class runs is one of the kernel's copying ones, each defined beside a
	deepCopySnapshotIn: (IdentityObject's, the hashed collections', the weak ones'); false when a
	class of mine defines its own after them — a protocol object answering itself (D174 (3)), or a
	class copying in a way of its own —, whose answer deepCopy then keeps. Asked only for a shared
	receiver."
	^ (self class whichClassIncludesSelector: #deepCopyInto:) includesSelector: #deepCopySnapshotIn:
]

{ #category : #copying }
IdentityObject >> deepCopySnapshotInto: copies [
	"My atomicCopy, recorded in copies as my deep copy before what it holds is visited — so that a
	cycle back to me finds it —, then deep-copied in place outside the transaction
	(deepCopySnapshotIn:): no second copy of the snapshot, nor of the array its postCopy made."
	| snapshot |
	snapshot := self atomicCopy.
	copies at: self put: snapshot.
	snapshot deepCopySnapshotIn: copies.
	^ snapshot
]

{ #category : #copying }
IdentityObject >> deepCopySnapshotIn: copies [
	"I am a copy already — a snapshot atomicCopy took, or an object its postCopy made —, the
	caller's own and reachable from nothing else: my slots are replaced by their deep copies in
	place (deepCopySlotsIn:). A class whose postCopy gives the copy objects of its own adopts them
	first (deepCopyAdoptedIn:: OrderedCollection's array, Stack's elements, Bag's counts), so that
	they are visited in place rather than copied again; the hashed collections keep their array
	unless a member's copy is another object."
	self deepCopySlotsIn: copies
]

{ #category : #copying }
IdentityObject >> deepCopyAdoptedIn: copies [
	"My owner's postCopy made me in its snapshot: I am my own deep copy, recorded so that my
	owner's slot keeps me, and what I hold is deep-copied in place (deepCopySnapshotIn:)."
	copies at: self put: self.
	self deepCopySnapshotIn: copies
]

{ #category : #copying }
IdentityObject >> deepCopyIn: copies [
	"My copy in copies; else, when the caller owns me, a new one (deepCopyInto:); else myself,
	recorded as my own copy so that I am asked once (D174 (3))."
	^ copies at: self ifAbsent: [
		self isOwnedByCaller
			ifTrue: [ self deepCopyInto: copies ]
			ifFalse: [ copies at: self put: self ] ]
]

{ #category : #copying }
IdentityObject >> deepCopyInto: copies [
	"A new shallow copy of me, recorded in copies before my fields are visited — so that a
	cycle back to me finds it —, whose named and indexed pointer slots then hold the deep copies
	of what mine hold. Classes whose state is not their slots' sum override this — the hashed
	collections, which add their members' copies afresh, each placed by its own hash (Set,
	Dictionary, WeakIdentitySet, WeakIdentityKeyDictionary) — or answer themselves (the protocol
	objects)."
	| copy |
	copy := self shallowCopy.
	copies at: self put: copy.
	copy deepCopySlotsIn: copies.
	^ copy
]

{ #category : #copying }
IdentityObject >> deepCopySlotsIn: copies [
	"Replace each of my named slots, and my indexed slots when they hold objects, by its deep
	copy."
	1 to: self class instSize do: [ :index |
		self instVarAt: index put: ((self instVarAt: index) deepCopyIn: copies) ].
	(self class instanceShape == #pointers) ifTrue: [
		1 to: self basicSize do: [ :index |
			self basicAt: index put: ((self basicAt: index) deepCopyIn: copies) ] ]
]

{ #category : #accessing }
IdentityObject >> objectId [
	"My stable numeric object ID (spec §2.1; ADR-001; ADR-021 D.3): a 48-bit Integer unique
	within the image's identity domain, assigned by the runtime's side table when first observed —
	observing reserves it (§2.5), so the inspector asks only on request — and unchanged ever
	after, across collections and across a save and restore of the image; never an address, never
	the identity hash. A value has no allocation identity and no ID (§2.1): this method is an
	identity object's, and the primitive refuses a value before any reservation.
	ResourceExhausted when the identity domain is spent."
	<primitive: #objectId>
	^ self error: 'only an identity object has an object ID (§2.1)'
]
