"I collect the elements of a CapturePlan for CapturePlan build: [ :plan | ... ] (ADR-013 §2), the
cascade form of a plan: CapturePlan build: [ :plan | plan snapshot: #counter; snapshot: #total ]
answers a plan equal to #(counter total) asCapturePlan. I am an ordinary identity object owned
by the process that builds the plan and used only inside the block: build: closes me and answers
the plan, after which every message of mine signals Error. snapshot: aSymbol adds a snapshot
entry for the var cell aSymbol names (§6.8.5), snapshotAll: anArray one for each of its names;
a name already present is not added again (the compatible repeated policy of §6.8.6), so the
plan keeps the first occurrence as , does. A name that is not a Symbol is InvalidArgument at
once. Snapshot names given here are resolved at boundary setup, not at compile time (ADR-013,
Consequences). The borrow messages (exclusive:, readOnly:, exclusiveEach:, sequential: and
borrow: for any BorrowRequest) and the allocation messages (allocate:into:, allocate:fromLease:
and request: for any AllocationRequest) add requests in order (ADR-018 B.1), so ADR-013's §2
example holds as written: CapturePlan build: [ :plan | plan snapshot: #total; exclusive: part;
allocate: #growth into: region ]. What I collect, and the plan I answer, are made in the
process's own region whatever allocation domain is selected (inOwnRegion:), as a CapturePlan
is: a builder that allocates under its lease describes its descendants' plans with me (WS-C5)."
Class {
	#name : #CapturePlanBuilder,
	#superclass : #IdentityObject,
	#instVars : [ 'names', 'borrows', 'allocations', 'closed' ],
	#category : 'Kernel-Closures'
}

{ #category : #initialization }
CapturePlanBuilder >> initialize [
	names := OrderedCollection new.
	borrows := OrderedCollection new.
	allocations := OrderedCollection new.
	closed := false
]

{ #category : #borrowing }
CapturePlanBuilder >> borrow: aBorrowRequest [
	"Add a borrow request (ADR-018 B.1)."
	self checkOpen.
	(aBorrowRequest isKindOf: BorrowRequest) ifFalse: [ ^ InvalidArgument signal: 'borrow: takes a BorrowRequest, not ', aBorrowRequest printString ].
	self inOwnRegion: [ borrows add: aBorrowRequest ]
]

{ #category : #borrowing }
CapturePlanBuilder >> exclusive: aFootprint [
	"Borrow aFootprint exclusively (BorrowRequest exclusive:, §4.15.4)."
	self borrow: (BorrowRequest exclusive: aFootprint)
]

{ #category : #borrowing }
CapturePlanBuilder >> readOnly: aFootprint [
	"Borrow aFootprint read-only (BorrowRequest readOnly:, §4.15.5)."
	self borrow: (BorrowRequest readOnly: aFootprint)
]

{ #category : #borrowing }
CapturePlanBuilder >> exclusiveEach: footprints [
	"Lend footprint i to child or invocation i (BorrowRequest exclusiveEach:, §4.16.3)."
	self borrow: (BorrowRequest exclusiveEach: footprints)
]

{ #category : #borrowing }
CapturePlanBuilder >> sequential: aFootprint [
	"Lend aFootprint to the invocations in input order (BorrowRequest sequential:, §4.16.4)."
	self borrow: (BorrowRequest sequential: aFootprint)
]

{ #category : #allocating }
CapturePlanBuilder >> request: anAllocationRequest [
	"Add an allocation request (ADR-018 B.1, C)."
	self checkOpen.
	(anAllocationRequest isKindOf: AllocationRequest) ifFalse: [ ^ InvalidArgument signal: 'request: takes an AllocationRequest, not ', anAllocationRequest printString ].
	self inOwnRegion: [ allocations add: anAllocationRequest ]
]

{ #category : #allocating }
CapturePlanBuilder >> allocate: aSymbol into: aRegion [
	"Request an allocation lease named aSymbol into aRegion (AllocationRequest
	into:named:, §4.21.2)."
	self request: (AllocationRequest into: aRegion named: aSymbol)
]

{ #category : #allocating }
CapturePlanBuilder >> allocate: aSymbol fromLease: anAllocationLease [
	"Request an allocation lease named aSymbol redelegated from anAllocationLease
	(AllocationRequest fromLease:named:, §4.22.3)."
	self request: (AllocationRequest fromLease: anAllocationLease named: aSymbol)
]

{ #category : #building }
CapturePlanBuilder >> snapshot: aSymbol [
	"Add a snapshot entry for the mutable cell named aSymbol."
	self checkOpen.
	aSymbol isSymbol ifFalse: [ ^ InvalidArgument signal: 'a capture plan names its cells with Symbols, not ', aSymbol printString ].
	(names includes: aSymbol) ifFalse: [ self inOwnRegion: [ names add: aSymbol ] ]
]

{ #category : #building }
CapturePlanBuilder >> snapshotAll: cellNames [
	"Add a snapshot entry for each name of cellNames (an Array of Symbols), in order."
	self checkOpen.
	(cellNames isCollection and: [ cellNames isSymbol not ]) ifFalse: [ ^ InvalidArgument signal: 'snapshotAll: takes an Array of Symbols, not ', cellNames printString ].
	cellNames do: [ :each | self snapshot: each ]
]

{ #category : #building }
CapturePlanBuilder >> plan [
	"The plan described so far, a completed CapturePlan; closes me (sent by CapturePlan
	build:)."
	self checkOpen.
	closed := true.
	^ self inOwnRegion: [ CapturePlan snapshotting: names asArray borrowing: borrows asArray allocating: allocations asArray ]
]

{ #category : #testing }
CapturePlanBuilder >> isClosed [
	^ closed
]

{ #category : #private }
CapturePlanBuilder >> inOwnRegion: aBlock [
	"Evaluate aBlock — a change of what I collect, or the making of the plan — with the
	process's own region as the allocation domain (ADR-018 C.2), so a request is never stored
	into storage of a selected lease's destination."
	AllocationDomain current isNil ifTrue: [ ^ aBlock value ].
	^ AllocationDomain select: nil during: aBlock
]

{ #category : #private }
CapturePlanBuilder >> checkOpen [
	closed ifTrue: [ ^ self error: 'a CapturePlanBuilder is used only inside the block of CapturePlan build:' ]
]

{ #category : #printing }
CapturePlanBuilder >> printOn: aStream [
	aStream nextPutAll: 'a CapturePlanBuilder'.
	closed ifTrue: [ aStream nextPutAll: ' (closed)' ]
]
