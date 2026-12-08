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
	(isShared) — each of my slots, and then my array's, is one shared access on its own (§3.2,
	§4.14.2), so the copy is made inside Transaction atomic: (atomicCopy; slice WS-K72, D178): one
	consistent view, never a count from one commit and elements from another."
	^ self isShared ifTrue: [ self atomicCopy ] ifFalse: [ self shallowCopy postCopy ]
]

{ #category : #copying }
IdentityObject >> atomicCopy [
	"My shallow copy and its postCopy in one transaction (§16.1, §16.3): my slots and what postCopy
	reads are one view; a commit between two of the reads runs the copy again, so postCopy may run
	more than once and must have no effect but on the copy — every postCopy of the kernel copies an
	array or a collection of the copy's own. Inside the caller's transaction the copy is part of it
	(flattened nesting, §18.1). The copy is the transaction's allocation and outlives its commit in
	the caller's allocation domain, as copy allocates (§4.12.2). An exception postCopy lets escape
	reaches the caller as its reconstruction (§18.2). copy and the deep copies' deepCopyInto: send
	me for a shared receiver (D178)."
	^ Transaction atomic: [ self shallowCopy postCopy ]
]

{ #category : #copying }
IdentityObject >> deepCopy [
	"See Object >> deepCopy: the receiver is copied as copy would allocate it, whoever owns it — a
	shared one from its snapshot, taken in one transaction (deepCopyInto:) —; a read-only receiver,
	a literal array, is its own copy, as copy answers it."
	self isReadOnly ifTrue: [ ^ self ].
	^ self deepCopyInto: IdentityDictionary new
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
	objects). Only a deep copy's own receiver may be shared (deepCopyIn: answers every other
	referent that is not the caller's as itself): its copy is then its atomicCopy, a snapshot of my
	slots and my array taken in one transaction, the caller's own, whose fields the deep copy then
	visits outside the transaction (slice WS-K72, D178)."
	| copy |
	copy := self isShared ifTrue: [ self atomicCopy ] ifFalse: [ self shallowCopy ].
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
