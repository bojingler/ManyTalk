"I describe a borrow (spec §4.15.1; ADR-018 B.1): a value a structured operation's plan carries
in its one under: argument (ADR-013), whose fields the plan resolver reads by position
(mt_core::layout::borrow_request).

- mode: #exclusive (§4.15.4) or #readOnly (§4.15.5);
- footprint: the registered FootprintDescriptor lent — for exclusiveEach: an Array of them,
  footprint i going to invocation or fork i (§4.16.3);
- delegation: what the borrower may lend on (§4.15.2, ADR-018 B.8): #none, #readOnly (read-only
  sub-borrows inside its footprint) or #partition (disjoint exclusive or read-only sub-borrows);
- assignment: #single (one footprint for the child, or for every invocation), #each (a disjoint
  plan, exclusiveEach:) or #sequential (sequential lending in input order, sequential:,
  §4.16.4).

	scope fork: [ self rebalance: tree ] under: (BorrowRequest exclusive: treeFootprint).
	items parallelDo: [ :each | each update ] under: (BorrowRequest exclusiveEach: slots).

Creating me reads no protected contents and grants nothing (§4.15.1, §7.5: descriptive only). What no
operation could use is refused then: another mode or delegation (InvalidArgument), and what is no
footprint (InvalidFootprint). The issuer's authority, the footprints' validity and their compatibility with live grants are
checked at the operation's compound acceptance (ADR-018 B.3), where an accepted borrow becomes
the child's BorrowLease. My fields are my equality key: two requests over the same footprint
with the same mode, delegation and assignment are equal (a descriptor contributes its identity,
§1.4); the footprints of an exclusiveEach: count by their sequence (key: a chain of Association
values, derived at creation), not by the identity of the Array that holds them.

I answer the one-element plan that holds me (asCapturePlan, ADR-013 §2), so an operation takes
me as its under: argument and a composition as an element: #(total) asCapturePlan ,
(BorrowRequest readOnly: aFootprint); , composes from me too, (BorrowRequest exclusive: slots) ,
(AllocationRequest into: region named: #growth) (WS-C5). A lexical cell is never lent (ADR-018 B.9; borrowed bindings
are an extension of §6.8.5 that ManyTalk does not provide): a footprint that is a Symbol names a
binding, and the operation refuses it with InvalidCapture before acceptance."
Class {
	#name : #BorrowRequest,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #mode, #footprint, #delegation, #assignment, #key ],
	#equalityKey : [ #mode, #key, #delegation, #assignment ],
	#category : 'Kernel-Ownership'
}

{ #category : #'instance creation' }
BorrowRequest class >> mode: aMode footprint: aFootprint delegation: aDelegation assignment: anAssignment [
	"The request with every field given, made in the current process's own region whatever
	allocation domain is selected (ADR-018 C.2; WS-F3.6): a request names descriptors of the
	issuer's storage, which fresh storage of a lease's destination may not hold, and a builder
	describes its plans while it allocates under a lease (spec §4.22.11)."
	AllocationDomain current isNil ifFalse: [
		^ AllocationDomain select: nil during: [
			self mode: aMode footprint: aFootprint delegation: aDelegation assignment: anAssignment ] ].
	self checkMode: aMode footprint: aFootprint delegation: aDelegation assignment: anAssignment.
	^ self basicNew
		setMode: aMode footprint: aFootprint delegation: aDelegation assignment: anAssignment key: (self keyOf: aFootprint);
		complete
]

{ #category : #private }
BorrowRequest class >> checkMode: aMode footprint: aFootprint delegation: aDelegation assignment: anAssignment [
	"Refuse here what no operation could use, where the program wrote it, and not in the failure of a child.
	Whether a footprint is still registered, and who may lend it, is the operation's question, and so is
	a Symbol in its place, which names a variable (InvalidCapture)."
	(#(#exclusive #readOnly) includes: aMode)
		ifFalse: [ ^ InvalidArgument signal: 'a borrow is #exclusive or #readOnly, not ' , aMode printString ].
	(#(#none #readOnly #partition) includes: aDelegation)
		ifFalse: [ ^ InvalidArgument signal: 'who borrows may lend on #none, #readOnly or #partition, not ' , aDelegation printString ].
	(#(#single #each #sequential) includes: anAssignment)
		ifFalse: [ ^ InvalidArgument signal: 'a borrow is assigned #single, #each or #sequential, not ' , anAssignment printString ].
	(aFootprint isArray and: [ anAssignment ~~ #each ])
		ifTrue: [ ^ InvalidFootprint signal: 'a borrow lends one registered footprint, and no Array of them: one for each child is lent with exclusiveEach:' ].
	(aFootprint isArray ifTrue: [ aFootprint ] ifFalse: [ { aFootprint } ]) do: [ :each |
		((each isKindOf: FootprintDescriptor) or: [ each isSymbol ]) ifFalse: [
			^ InvalidFootprint signal: 'a borrow lends a registered footprint (a FootprintDescriptor), and no instance of ' , (Behavior nameOf: each class) ] ]
]

{ #category : #private }
BorrowRequest class >> keyOf: aFootprint [
	"The equality key of a footprint field: the descriptor itself, or the footprints of an
	exclusiveEach: as a chain of Association values in order (descriptor -> rest, nil at the end)."
	aFootprint isArray ifFalse: [ ^ aFootprint ].
	^ aFootprint reversed inject: nil into: [ :rest :each | Association key: each value: rest ]
]

{ #category : #'instance creation' }
BorrowRequest class >> exclusive: aFootprint [
	"An exclusive borrow of aFootprint without delegation (§4.15.1, §4.15.4)."
	^ self mode: #exclusive footprint: aFootprint delegation: #none assignment: #single
]

{ #category : #'instance creation' }
BorrowRequest class >> readOnly: aFootprint [
	"A read-only borrow of aFootprint without delegation (§4.15.5)."
	^ self mode: #readOnly footprint: aFootprint delegation: #none assignment: #single
]

{ #category : #'instance creation' }
BorrowRequest class >> exclusive: aFootprint delegation: aDelegation [
	"An exclusive borrow whose holder may lend on as aDelegation permits: #none, #readOnly or
	#partition (§4.15.2)."
	^ self mode: #exclusive footprint: aFootprint delegation: aDelegation assignment: #single
]

{ #category : #'instance creation' }
BorrowRequest class >> readOnly: aFootprint delegation: aDelegation [
	"A read-only borrow whose holder may lend on read-only (aDelegation #readOnly) or not at all
	(#none) (§4.15.2)."
	^ self mode: #readOnly footprint: aFootprint delegation: aDelegation assignment: #single
]

{ #category : #'instance creation' }
BorrowRequest class >> exclusiveEach: footprints [
	"A disjoint plan (§4.16.3): footprint i of the sequence footprints is lent exclusively to
	invocation or fork i; overlapping footprints are InvalidFootprint before any child starts.
	The request and its copy of the footprints are made in the current process's own region (see
	mode:footprint:delegation:assignment:): what the sequence holds later changes nothing in the
	request."
	AllocationDomain current isNil ifFalse: [
		^ AllocationDomain select: nil during: [ self exclusiveEach: footprints ] ].
	^ self mode: #exclusive footprint: footprints asArray copy delegation: #none assignment: #each
]

{ #category : #'instance creation' }
BorrowRequest class >> sequential: aFootprint [
	"Sequential lending (§4.16.4): aFootprint is lent exclusively to one invocation at a time,
	in input order, each grant after its predecessor returned."
	^ self mode: #exclusive footprint: aFootprint delegation: #none assignment: #sequential
]

{ #category : #initialization }
BorrowRequest >> setMode: aMode footprint: aFootprint delegation: aDelegation assignment: anAssignment key: aKey [
	mode := aMode.
	footprint := aFootprint.
	delegation := aDelegation.
	assignment := anAssignment.
	key := aKey
]

{ #category : #accessing }
BorrowRequest >> mode [
	"#exclusive or #readOnly."
	^ mode
]

{ #category : #accessing }
BorrowRequest >> footprint [
	"The FootprintDescriptor lent, or for exclusiveEach: a fresh Array of them each time, made in the
	process's own region: storing into it changes nothing in me. A process that may not read them can
	ask the answer for its size alone."
	footprint isArray ifFalse: [ ^ footprint ].
	AllocationDomain current isNil ifFalse: [ ^ AllocationDomain select: nil during: [ self footprintsForCaller ] ].
	^ self footprintsForCaller
]

{ #category : #private }
BorrowRequest >> footprintsForCaller [
	"A copy of my Array, or the Array itself for a process that may neither read nor write it."
	^ [ footprint copy ] on: OwnershipError do: [ :e | e return: footprint ]
]

{ #category : #accessing }
BorrowRequest >> delegation [
	"#none, #readOnly or #partition (§4.15.2)."
	^ delegation
]

{ #category : #accessing }
BorrowRequest >> assignment [
	"#single, #each or #sequential."
	^ assignment
]

{ #category : #converting }
BorrowRequest >> asCapturePlan [
	"The plan that borrows as I describe and requests nothing else (ADR-013 §2), made in the
	process's own region whatever allocation domain is selected, as every plan is (CapturePlan
	class >> snapshotting:borrowing:allocating:)."
	AllocationDomain current isNil ifFalse: [ ^ AllocationDomain select: nil during: [ self asCapturePlan ] ].
	^ CapturePlan snapshotting: nil borrowing: { self } allocating: nil
]

{ #category : #composing }
BorrowRequest >> , aPlanOrElement [
	"The plan of my request followed by the elements of aPlanOrElement (anything that answers
	asCapturePlan), so a plan of requests is written as ADR-013 §2 writes it:
	(BorrowRequest exclusive: slots) , (AllocationRequest into: region named: #growth)."
	^ self asCapturePlan , aPlanOrElement
]

{ #category : #testing }
BorrowRequest >> isExclusive [
	^ mode == #exclusive
]

{ #category : #printing }
BorrowRequest >> printOn: aStream [
	aStream nextPutAll: 'a BorrowRequest('; print: mode; space; print: assignment; nextPut: $)
]
