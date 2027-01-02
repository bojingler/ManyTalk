"I am the root of the identity branch (spec §1). My instances have allocation identity: == is
true exactly for the same object, identityHash is definitive before application code can
observe it (§2.2), and every instance lives in exactly one owned region (§4.3), so access to its
slots passes the access barrier.

I hold the defaults of = and hash, identity and the identity hash. My subclasses may define an
additional equality within the identity branch by overriding both, equal objects with equal hashes;
this never changes allocation identity. Such an = decides between two identity objects alone: with
a value on either side = is false, and with a stand-in of a remote object it is ==, and no method runs
(§1.7.4, §1.12). objectId answers my stable numeric object ID (spec §2.1; ADR-001; ADR-021 D.3, slice WS-A11.1):
assigned when first observed, the same ever after and across collections and a save and restore
of the image; a value, having no allocation identity, has none."
Class {
	#name : #IdentityObject,
	#superclass : #Object,
	#category : 'Kernel-Objects'
}

{ #category : #comparing }
IdentityObject >> = anObject [
	"The default equality of two identity objects: identity (§1.7.4). A subclass that overrides me
	overrides hash too. Sent only with an identity object: = with a value is false, and ~= is the
	negation of my answer, both the runtime's."
	<primitive: #semanticEqual>
	self primitiveFailed
]

{ #category : #comparing }
IdentityObject >> hash [
	"The default hash: the definitive identity hash (§2.2), stable across relocation and image save.
	Equal objects answer equal hashes, so a subclass that overrides = overrides me."
	<primitive: #semanticHash>
	self primitiveFailed
]

{ #category : #testing }
IdentityObject >> isValue [
	^ false
]

{ #category : #copying }
IdentityObject >> copy [
	"A shallow copy of me, then postCopy, which copies what my state owns (a collection's array):
	a new object of my class, allocated where the caller allocates (§4.12.2), whose slots refer to
	the objects mine refer to. Reading me suffices, and the copy can be written also where I am
	read-only (§28.2). Owned by the caller, or read-only, I cannot
	change while I am copied, and the copy is made as it is. When another execution may write me —
	I am an object of region 0 or of a shared region (basicIsShared) — each of my slots, and then my
	array's, is one shared access on its own (§3.2, §4.14.2), so the copy is made inside
	Transaction atomic: (atomicCopy; slice WS-K72, D178): one consistent view, never a count from
	one commit and elements from another; it may then retry without bound, an exception escaping it
	arrives reconstructed and not resumable, and postCopy's I/O is refused (atomicCopy). deepCopy
	copies what I refer to as well, the whole graph read in one moment (Object >> deepCopy, D180).
	ProtectedObjectError where I am a protected runtime object (basicIsProtected, §28.2)."
	^ self basicIsShared ifTrue: [ self atomicCopy ] ifFalse: [ self shallowCopy postCopy ]
]

{ #category : #copying }
IdentityObject >> atomicCopy [
	"My shallow copy and its postCopy in one transaction (§16.1, §16.3): my slots and what postCopy
	reads are one view; a commit between two of the reads runs the copy again, so postCopy may run
	more than once and must have no effect but on the copy — every postCopy of the kernel copies an
	array or a collection of the copy's own. Inside the caller's transaction the copy is part of it
	(flattened nesting, §18.1). The copy is the transaction's allocation and outlives its commit in
	the caller's allocation domain, as copy allocates (§4.12.2). copy sends me for a receiver
	another execution may write (basicIsShared; slice WS-K72, D178), which then differs from an
	owned receiver's copy, as a deep copy of a graph that reaches such an object does (Object >>
	deepCopy, D180):
	- a copy of a collection other executions keep committing to retries until it gets a view, with
	  no bound — no serial mode after repeated retries (ADR-019 B.9);
	- an exception shallowCopy or postCopy lets escape reaches the caller as its reconstruction
	  after the rollback, or as a TransactionFailure when its class declares no escape schema, and
	  is not resumable (§18.2, §18.3);
	- a Notification or Warning they signal stays inside the transaction: a handler of the
	  caller's outside the copy does not receive it (D33);
	- a postCopy's forbidden effect (I/O, a code change) is refused with TransactionEffectError;
	- in a runtime without transaction hooks Transaction atomic: fails, and so does the copy of a
	  region-0 object.
	Of a protected object no copy is made, and no transaction begins for it."
	self basicIsProtected ifTrue: [ ^ self shallowCopy ].
	^ Transaction atomic: [ self shallowCopy postCopy ]
]

{ #category : #copying }
IdentityObject >> deepCopy [
	"See Object >> deepCopy, which states the rule: the walk begins at me (DeepCopies >>
	deepCopyOf:), so that I am copied, or answered as myself, as any object the walk reaches is
	(deepCopyIn:). For TESSERA the walk's map is a LocalDeepCopies, DeepCopies' own but
	for a graph that holds stand-ins of remote objects (ADR-T01 D.11). A protected runtime object is
	refused where it is itself asked (§28.2), as copy refuses it, and kept where the walk reaches it."
	self basicIsProtected ifTrue: [ ^ self shallowCopy ].
	^ LocalDeepCopies deepCopyOf: self
]

{ #category : #copying }
IdentityObject >> deepCopiesBySnapshot [
	"Whether deepCopy reads me and copies me, from the one moment's state it reads — inside its one
	transaction when another execution may write me (D180): true, unless I am a protected runtime
	object (basicIsProtected, §28.2): such a one is kept. A class of ordinary objects whose
	instances are their own deep copies — a Kernel-Shared facility or a facility of the system (D174
	(3), D180) — answers false itself, beside its deepCopyInto: answering self. deepCopyIn: then
	answers its instance as itself without reading it, so that no transaction is entered for it."
	^ self basicIsProtected not
]

{ #category : #copying }
IdentityObject >> deepCopyIn: copies [
	"Me as a referent of a deep copy (D180): my copy in copies; else myself, recorded as my own copy
	so that I am asked once, when I am no object of a region (basicIsInRegion: read-only, or
	runtime-protected storage) or my class answers me as my own deep copy (deepCopiesBySnapshot);
	else a new copy (deepCopyInto:), read through the access barrier — after copies has made sure,
	when another execution may write me (basicIsShared), that the walk runs inside one transaction
	(DeepCopies >> ensureTransaction). The decision is mine, made in this method, so that a class
	with a route of its own decides in its own deepCopyIn:: the walk sends a referent nothing else."
	^ copies at: self ifAbsent: [
		(self basicIsInRegion and: [ self deepCopiesBySnapshot ])
			ifTrue: [
				self basicIsShared ifTrue: [ copies ensureTransaction ].
				self deepCopyInto: copies ]
			ifFalse: [ copies at: self put: self ] ]
]

{ #category : #copying }
IdentityObject >> deepCopyInto: copies [
	"A new shallow copy of me, recorded in copies before my fields are visited — so that a
	cycle back to me finds it —, whose named and indexed pointer slots then hold the deep copies
	of what mine hold (deepCopySlotsIn:). Classes whose state is not their slots' sum override this —
	the hashed collections, which add their members' copies afresh, each placed by its own hash
	(Set, Dictionary, WeakIdentitySet, WeakIdentityKeyDictionary) — or answer themselves (the
	facilities, which then answer false to deepCopiesBySnapshot too). An
	override must answer, and record in copies, a copy of its receiver, and write nothing but the
	copies it makes: when the graph reaches an object another execution may write, it runs inside
	the deep copy's one transaction (D180), where I/O, actor requests and the other effects of
	§16.6 are refused (TransactionEffectError), and it may run more than once; so it may, in or out
	of a transaction, when the graph holds a stand-in of a remote object, at which the walk begins
	anew (LocalDeepCopies, ADR-T01 D.11)."
	| copy |
	copy := self shallowCopy.
	copies at: self put: copy.
	copy deepCopySlotsIn: copies.
	^ copy
]

{ #category : #copying }
IdentityObject >> deepCopySlotsIn: copies [
	"Replace each of my named slots, and my indexed slots when they hold objects, by what copies
	answers for the object it holds (DeepCopies >> copyOf:inVariableOf:, copyOf:inElement:of:): its
	deep copy."
	self deepCopyNamedSlotsAfter: nil in: copies.
	(self class instanceShape == #pointers) ifTrue: [
		1 to: self basicSize do: [ :index |
			self
				basicAt: index
				put: (copies copyOf: (self basicAt: index) inElement: index of: self) ] ]
]

{ #category : #copying }
IdentityObject >> deepCopyNamedSlotsAfter: aClass in: copies [
	"Replace what each of my named slots past aClass's, all for nil, holds by what copies answers for it
	(DeepCopies >> copyOf:inVariableOf:): the slots a subclass of aClass adds, when aClass
	rebuilds its own state in its deepCopyInto: (the hashed collections, the weak ones, Bag) rather
	than copying it slot by slot. Sent to a copy. Each copy is stored as soon as it is made, for who finds me
	unfinished in copies, a Set that I am a member of and that asks for my hash, or a part that looks at me: then the variables
	before the current one hold their copies already, the others still the originals. While a copy is made, a
	change of my class (§28.3) may give my variables other places and other names, or take one away. So I read all of them first, in
	one step, and store each copy where the object lies that it is the copy of."
	| parts made var first |
	parts := self basicNamedSlotsAfter: aClass names: false.
	made := Array new: parts size.
	first := 1.
	1 to: parts size do: [ :index |
		| part copy |
		part := parts at: index.
		copy := copies copyOf: part inVariableOf: self.
		made at: index put: copy.
		"Nothing to store, or what has to wait for one that is still to come (basicReplaceNamedSlots:by:from:to:after:)."
		((copy == part and: [ first = index ]) or: [ self basicReplaceNamedSlots: parts by: made from: first to: index after: aClass ])
			ifTrue: [ first := index + 1 ] ]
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
	^ self error: 'only an identity object has an object ID'
]
