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
	Owned by the caller, I cannot change while I am copied. In region 0 or a shared region each of
	my slots, and then my array's, is read on its own (§3.2, §4.14.2): outside a transaction another
	execution's commit can land between the reads, so the copy may mix two states — a collection's
	count from one and its elements from the other. Copy such an object inside Transaction atomic:
	for one consistent view."
	^ self shallowCopy postCopy
]

{ #category : #copying }
IdentityObject >> deepCopy [
	"See Object >> deepCopy: the receiver is copied as copy would allocate it, whoever owns it; a
	read-only receiver, a literal array, is its own copy, as copy answers it."
	self isReadOnly ifTrue: [ ^ self ].
	^ self deepCopyInto: IdentityDictionary new
]

{ #category : #copying }
IdentityObject >> deepCopyIn: copies [
	"My copy in copies; else, when the caller holds me as its own (isOwnedByCaller), a new one
	(deepCopyInto:); else myself, recorded as my own copy so that I am asked once (D174 (3))."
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
